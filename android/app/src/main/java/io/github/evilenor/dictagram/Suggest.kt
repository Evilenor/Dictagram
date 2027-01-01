package io.github.evilenor.dictagram

import java.text.Normalizer
import java.util.Locale
import kotlin.math.abs

// Word suggestions. No Android code here, so CI can unit test it.

/** The words of one language and how often each is used. [near] is which letters sit beside which. */
class Lexicon(entries: Map<String, Int>, private val near: Map<Char, String> = emptyMap()) {
    private val words: Array<String> = entries.keys.toTypedArray().also { it.sort() }
    private val counts = IntArray(words.size) { entries.getValue(words[it]) }
    private val total = counts.fold(0L) { sum, n -> sum + n }.coerceAtLeast(1L).toFloat()
    /** words written with marks, found by their bare letters: "ozum" leads to "özüm" */
    private val marks = HashMap<String, Int>()
    /** the letters the words are made of, for guessing at slips */
    private val alphabet: String

    init {
        val seen = HashMap<Char, Int>()
        for (i in words.indices) {
            val word = words[i]
            for (c in word) seen[c] = (seen[c] ?: 0) + 1
            val bare = Suggest.bare(word)
            if (bare != word) {
                val other = marks[bare]
                if (other == null || counts[other] < counts[i]) marks[bare] = i
            }
        }
        alphabet = seen.entries.sortedByDescending { it.value }.take(40).map { it.key }.joinToString("")
    }

    val size get() = words.size

    /** every word with its part of everything written */
    fun each(see: (String, Float) -> Unit) {
        for (i in words.indices) see(words[i], counts[i] / total)
    }

    /** 0 for a word that is not known, else its part of everything written */
    fun share(word: String): Float {
        val i = words.binarySearch(word)
        return if (i < 0) 0f else counts[i] / total
    }

    /** the most used word that is [bare] once its marks are added */
    fun marked(bare: String): Pair<String, Float>? =
        marks[Suggest.bare(bare)]?.let { if (words[it] == bare) null else words[it] to counts[it] / total }

    /** the most used words that begin with [prefix] */
    fun complete(prefix: String, most: Int): List<Pair<String, Float>> {
        var i = words.binarySearch(prefix).let { if (it < 0) -it - 1 else it }
        val best = ArrayList<Int>(most + 1)
        while (i < words.size && words[i].startsWith(prefix)) {
            val at = best.indexOfFirst { counts[it] < counts[i] }
            if (at >= 0) best.add(at, i) else if (best.size < most) best.add(i)
            if (best.size > most) best.removeAt(best.size - 1)
            i++
        }
        return best.map { words[it] to counts[it] / total }
    }

    /** Known words one slip away from [word], each scored by how used it is and how likely the slip. */
    fun slips(word: String): Map<String, Float> {
        val found = HashMap<String, Float>()
        fun see(candidate: String, likely: Float) {
            val score = share(candidate) * likely
            if (score > (found[candidate] ?: 0f)) found[candidate] = score
        }
        for (i in word.indices) {
            val head = word.substring(0, i)
            val tail = word.substring(i + 1)
            // one letter too many, more often a doubled one
            see(head + tail, if (i > 0 && word[i - 1] == word[i]) 0.1f else 0.05f)
            // two letters the wrong way round
            if (i + 1 < word.length && word[i] != word[i + 1])
                see(head + word[i + 1] + word[i] + word.substring(i + 2), 0.3f)
            // the key beside the right one
            for (c in alphabet) if (c != word[i]) see(head + c + tail, if (near[word[i]]?.contains(c) == true) 0.15f else 0.01f)
        }
        // a letter left out, most often the second of a pair
        for (i in 0..word.length) for (c in alphabet) {
            val doubled = i > 0 && word[i - 1] == c || i < word.length && word[i] == c
            see(word.substring(0, i) + c + word.substring(i), if (doubled) 0.25f else 0.1f)
        }
        return found
    }
}

/** What this person types, kept on the phone: their own words, and what follows what. */
class Learned {
    private val words = HashMap<String, Int>()
    private val pairs = HashMap<String, Int>()
    /** changed since it was last written out */
    var dirty = false

    @Synchronized
    fun add(language: String, previous: String, word: String, times: Int = 1) {
        val key = "$language\t$word"
        words[key] = (words[key] ?: 0) + times
        if (previous.isNotEmpty()) {
            val pair = "$language\t$previous\t$word"
            pairs[pair] = (pairs[pair] ?: 0) + times
        }
        trim(words, MOST, key)
        trim(pairs, MOST * 2, "$language\t$previous\t$word")
        dirty = true
    }

    /** Too much is kept: the least used quarter goes, so that new words have room to be typed again. */
    private fun trim(map: HashMap<String, Int>, most: Int, newest: String) {
        if (map.size <= most) return
        map.entries.filter { it.key != newest }.sortedBy { it.value }.take(map.size - most * 3 / 4)
            .map { it.key }.forEach { map.remove(it) }
    }

    @Synchronized
    fun count(language: String, word: String) = words["$language\t$word"] ?: 0

    /** own words that begin with [prefix], typed at least twice: one time may be a slip */
    @Synchronized
    fun starting(language: String, prefix: String): List<String> {
        val start = "$language\t$prefix"
        return words.entries.filter { it.value >= 2 && it.key.startsWith(start) }.map { it.key.substringAfter('\t') }
    }

    /** what has most often followed [previous] */
    @Synchronized
    fun after(language: String, previous: String): List<String> {
        val start = "$language\t$previous\t"
        return pairs.entries.filter { it.value >= 2 && it.key.startsWith(start) }
            .sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key })
            .take(3).map { it.key.substring(start.length) }
    }

    @Synchronized
    fun dump(): String = buildString {
        for ((key, n) in words) append("w\t").append(key).append('\t').append(n).append('\n')
        for ((key, n) in pairs) append("p\t").append(key).append('\t').append(n).append('\n')
    }

    @Synchronized
    fun read(text: String) {
        for (line in text.lineSequence()) {
            val part = line.split('\t')
            val n = part.last().toIntOrNull() ?: continue
            if (part[0] == "w" && part.size == 4) words["${part[1]}\t${part[2]}"] = n
            if (part[0] == "p" && part.size == 5) pairs["${part[1]}\t${part[2]}\t${part[3]}"] = n
        }
    }

    @Synchronized
    fun clear() {
        words.clear()
        pairs.clear()
        dirty = true
    }

    private companion object {
        const val MOST = 6000
    }
}

object Suggest {
    /** what ends a word and takes the space a picked suggestion left before it */
    const val SIGNS = ".,!?;:،؟؛۔।॥։።፣፤၊။។៕"

    /** English contractions typed without their apostrophe, only where the bare form is not a word of its own */
    private val CONTRACTIONS = listOf("I", "I'm", "I've", "don't", "can't", "didn't", "doesn't", "isn't", "wasn't",
        "aren't", "weren't", "wouldn't", "couldn't", "shouldn't", "haven't", "hasn't", "you're", "they're", "we've",
        "that's", "there's", "what's").associateBy { it.lowercase(Locale.ENGLISH).replace("'", "") }

    private const val MARKED = "əıöüğşçéèêëáàâäãåíìîïóòôõúùûñёآأإة"
    private const val PLAIN = "eiougsceeeeaaaaaaiiiioooouuunеاااه"

    /** a letter or a sign that belongs to one: the vowel signs of India's scripts are not letters to Unicode */
    fun letter(c: Char) = Character.isLetter(c) || mark(c) ||
        c == '\u200c' || c == '\u200d' || c == '\'' || c == '’'

    fun mark(c: Char): Boolean {
        val type = Character.getType(c)
        return type == Character.NON_SPACING_MARK.toInt() || type == Character.COMBINING_SPACING_MARK.toInt()
    }

    /** the word that ends at the cursor */
    fun word(before: CharSequence): String {
        var i = before.length
        while (i > 0 && letter(before[i - 1])) i--
        // letters stuck to a number are not a word
        if (i > 0 && before[i - 1].isDigit()) return ""
        while (i < before.length && !Character.isLetter(before[i])) i++
        return before.substring(i)
    }

    /** the word before the one at the cursor, when only spaces part them */
    fun previous(before: CharSequence): String {
        var i = before.length - word(before).length
        if (i == 0 || before[i - 1] != ' ') return ""
        while (i > 0 && before[i - 1] == ' ') i--
        return word(before.subSequence(0, i))
    }

    fun bare(word: String): String {
        val out = StringBuilder(word.length)
        for (c in word) {
            if (c == '\u200c' || c == '\u200d' || c == '\'' || c == '’') continue
            val at = MARKED.indexOf(c)
            out.append(if (at < 0) c else PLAIN[at])
        }
        return out.toString()
    }

    /** one spelling for each word: Persian lists and keyboards mix in the Arabic ye and kaf */
    fun normal(language: String, word: String) =
        if (language == "fa") word.replace('ي', 'ی').replace('ى', 'ی').replace('ك', 'ک') else word

    fun low(language: String, word: String) =
        Normalizer.normalize(normal(language, word).lowercase(Locale(language)), Normalizer.Form.NFC)

    /** an English word swiped without its apostrophe gets it back */
    fun contracted(language: String, word: String) = if (language == "en") CONTRACTIONS[word] ?: word else word

    /** "word count" lines into a map; signs, numbers and words this keyboard cannot write are left out */
    fun parse(language: String, lines: Sequence<String>): Map<String, Int> {
        val out = HashMap<String, Int>(65536)
        val writable = writable(language)
        for (line in lines) {
            val space = line.lastIndexOf(' ')
            if (space < 1) continue
            val count = line.substring(space + 1).trim().toIntOrNull() ?: continue
            val word = listed(language, line.substring(0, space))
            if (word.isEmpty() || word.length > 32 || !Character.isLetter(word[0]) || !word.all { letter(it) } ||
                !writable(word)) continue
            out[word] = (out[word] ?: 0) + count
        }
        return out
    }

    /** Malayalam's final consonants as older text writes them, and as one letter each */
    private val CHILLU = listOf('ണ', 'ന', 'ര', 'ല', 'ള', 'ക').zip(listOf('ൺ', 'ൻ', 'ർ', 'ൽ', 'ൾ', 'ൿ'))

    /** A published list's word in the spelling this keyboard writes: some lists were saved in an old one. */
    private fun listed(language: String, word: String): String {
        val low = low(language, word)
        return when (language) {
            // the Icelandic list was read with the wrong code page
            "is" -> low.replace('đ', 'ð').replace('ū', 'þ').replace('ķ', 'ó').replace('ũ', 'ý')
            // old Romanian text has the cedilla letters for the comma ones
            "ro" -> low.replace('ţ', 'ț').replace('ş', 'ș')
            // the Serbian list is in Latin letters, this keyboard in Cyrillic ones
            "sr" -> cyrillic(low)
            "ml" -> CHILLU.fold(low) { text, (from, to) ->
                val joined = text.replace("$from\u0d4d\u200d", to.toString())
                // the list's maker dropped the joiner of a word's last letter (a final ക് is a real one)
                if (from != '\u0d15' && joined.endsWith("$from\u0d4d")) joined.dropLast(2) + to else joined
            }
            // a stretched word is the same word
            "fa", "ar", "ur", "ps" -> low.replace("\u0640", "")
            else -> low
        }
    }

    private const val SERBIAN_LATIN = "abvgdđežzijklmnoprstćufhcčš"
    private const val SERBIAN_CYRILLIC = "абвгдђежзијклмнопрстћуфхцчш"

    private fun cyrillic(word: String): String {
        val pairs = word.replace("lj", "љ").replace("nj", "њ").replace("dž", "џ")
        return String(CharArray(pairs.length) { i ->
            val at = SERBIAN_LATIN.indexOf(pairs[i])
            if (at < 0) pairs[i] else SERBIAN_CYRILLIC[at]
        })
    }

    private fun apart(text: String) = Normalizer.normalize(text, Normalizer.Form.NFD)

    /**
     * Whether a word is made of letters and marks the language's keyboard has. Lists taken from film subtitles
     * hold words of other languages, which would only be offered by mistake.
     */
    private fun writable(language: String): (String) -> Boolean {
        val board = Layouts.board(language)
        if (board.code != language) return { true }
        // the Korean list holds syllables, which the keys build out of their letters
        if (language == "ko") return { word -> word.all { it in '\uac00'..'\ud7a3' } }
        val parts = hashSetOf('\'', '’', '\u200c', '\u200d')
        for (row in Layouts.rows(board)) for (key in row) if (key.act == Act.TEXT)
            for (text in key.more + key.out + key.up) for (c in apart(text)) parts.add(c)
        return { word -> apart(word).all { it in parts } }
    }

    /** which letters are beside which on this layout */
    fun neighbours(board: Board): Map<Char, String> {
        class Place(val c: Char, val row: Int, val x: Float)
        val places = ArrayList<Place>()
        Layouts.rows(board).dropLast(1).forEachIndexed { r, row ->
            val sum = row.sumOf { it.weight.toDouble() }.toFloat()
            val whole = maxOf(sum, 10f)
            var x = (whole - sum) / 2
            for (key in row) {
                if (key.act == Act.TEXT && key.out.length == 1) places.add(Place(key.out[0], r, (x + key.weight / 2) / whole))
                x += key.weight
            }
        }
        return places.associate { p ->
            p.c to places.filter { it.c != p.c && abs(it.row - p.row) <= 1 && abs(it.x - p.x) <= 0.13f }
                .map { it.c }.joinToString("")
        }
    }

    /** [word] in the capitals of [like] */
    fun shape(language: String, word: String, like: String): String {
        val locale = Locale(language)
        return when {
            like.length > 1 && like.any { it.isUpperCase() } && like.none { it.isLowerCase() } -> word.uppercase(locale)
            like.firstOrNull()?.isUpperCase() == true -> word.replaceFirstChar { it.toString().uppercase(locale) }
            else -> word
        }
    }

    /** Up to three words for what is being typed, the likeliest first. What was typed is always among them. */
    fun offer(lexicon: Lexicon?, learned: Learned, language: String, typed: String): List<String> {
        if (typed.isEmpty()) return emptyList()
        val low = low(language, typed)
        val scores = HashMap<String, Float>()
        fun see(word: String, value: Float) {
            val score = value * (1 + learned.count(language, word))
            if (score > (scores[word] ?: 0f)) scores[word] = score
        }
        learned.starting(language, low).forEach { see(it, 2e-5f) }
        var known = learned.count(language, low) >= 2
        if (lexicon != null) {
            lexicon.complete(low, 6).forEach { see(it.first, it.second) }
            lexicon.marked(low)?.let { see(it.first, it.second * 4) }
            if (lexicon.share(low) > 0f) known = true
            else if (!known && low.length >= 3) lexicon.slips(low).forEach { see(it.key, it.value) }
        }
        val best = scores.keys.filter { it != low }.sortedWith(compareByDescending<String> { scores[it] }.thenBy { it })
            .map { shape(language, it, typed) }.toMutableList()
        val contraction = if (language == "en") CONTRACTIONS[low]?.let { shape(language, it, typed) } else null
        if (contraction != null) best.add(0, contraction)
        val out = if (known && contraction == null || best.isEmpty()) listOf(typed) + best
        else listOf(best[0], typed) + best.drop(1)
        return out.distinct().take(3)
    }

    /** What the space bar may put in place of [typed], or null to leave it alone. */
    fun fix(lexicon: Lexicon?, learned: Learned, language: String, typed: String): String? {
        if (typed.isEmpty() || typed.length > 24 || !typed.all { letter(it) }) return null
        // capitals inside a word are meant: names and short forms
        if (typed.drop(1).any { it.isUpperCase() }) return null
        val low = low(language, typed)
        fun out(word: String) = shape(language, word, typed).takeIf { it != typed }
        if (language == "en") CONTRACTIONS[low]?.let { return out(it) }
        if (learned.count(language, low) >= 2 || lexicon == null) return null
        val marked = lexicon.marked(low)
        val share = lexicon.share(low)
        // a known word stays, unless the marked spelling is overwhelmingly the usual one
        if (share > 0f) return if (marked != null && marked.second > share * 50) out(marked.first) else null
        if (marked != null) return out(marked.first)
        if (low.length < 3) return null
        val slip = lexicon.slips(low).maxByOrNull { it.value } ?: return null
        return if (slip.value < (if (low.length == 3) 2e-4f else 3e-6f)) null else out(slip.key)
    }
}
