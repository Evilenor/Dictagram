package io.github.evilenor.dictagram

import java.text.Normalizer

// Two scripts are not typed one letter after another: Korean builds its letters into syllables, and Vietnamese
// is typed the Telex way, where plain letters give a vowel its mark and its tone. No Android code here, so CI
// can unit test it.

object Composer {
    // Korean: a syllable is a consonant, a vowel and perhaps a closing consonant, one character in Unicode
    private const val FIRST = "ㄱㄲㄴㄷㄸㄹㅁㅂㅃㅅㅆㅇㅈㅉㅊㅋㅌㅍㅎ"
    private const val MIDDLE = "ㅏㅐㅑㅒㅓㅔㅕㅖㅗㅘㅙㅚㅛㅜㅝㅞㅟㅠㅡㅢㅣ"
    /** what can close a syllable; the space stands for nothing */
    private const val LAST = " ㄱㄲㄳㄴㄵㄶㄷㄹㄺㄻㄼㄽㄾㄿㅀㅁㅂㅄㅅㅆㅇㅈㅊㅋㅌㅍㅎ"
    private const val SYLLABLES = 0xAC00

    /** two letters typed in turn that make one */
    private val PAIRS = mapOf(
        "ㅗㅏ" to 'ㅘ', "ㅗㅐ" to 'ㅙ', "ㅗㅣ" to 'ㅚ', "ㅜㅓ" to 'ㅝ', "ㅜㅔ" to 'ㅞ', "ㅜㅣ" to 'ㅟ', "ㅡㅣ" to 'ㅢ',
        "ㄱㅅ" to 'ㄳ', "ㄴㅈ" to 'ㄵ', "ㄴㅎ" to 'ㄶ', "ㄹㄱ" to 'ㄺ', "ㄹㅁ" to 'ㄻ', "ㄹㅂ" to 'ㄼ', "ㄹㅅ" to 'ㄽ',
        "ㄹㅌ" to 'ㄾ', "ㄹㅍ" to 'ㄿ', "ㄹㅎ" to 'ㅀ', "ㅂㅅ" to 'ㅄ',
    )
    private val PARTS = PAIRS.entries.associate { it.value to it.key }

    private fun pair(a: Char, b: Char) = PAIRS["$a$b"]

    private fun syllable(first: Int, middle: Int, last: Int) = (SYLLABLES + (first * 21 + middle) * 28 + last).toChar()

    private class Parts(val first: Int, val middle: Int, val last: Int)

    private fun parts(c: Char): Parts? {
        val at = c.code - SYLLABLES
        return if (at !in 0 until 19 * 21 * 28) null else Parts(at / 588, at % 588 / 28, at % 28)
    }

    /** What [before] and the letter [typed] after it become, or null when they stay two. */
    fun hangul(before: Char, typed: Char): String? {
        val vowel = MIDDLE.indexOf(typed)
        val was = parts(before)
        if (vowel >= 0) {
            if (was == null) {
                val first = FIRST.indexOf(before)
                if (first >= 0) return syllable(first, vowel, 0).toString()
                return pair(before, typed)?.toString()
            }
            if (was.last == 0) {
                val both = pair(MIDDLE[was.middle], typed) ?: return null
                return syllable(was.first, MIDDLE.indexOf(both), 0).toString()
            }
            // the closing consonant, or the second of two, opens the next syllable
            val closing = LAST[was.last]
            val split = PARTS[closing]
            val keep = if (split == null) 0 else LAST.indexOf(split[0])
            val next = FIRST.indexOf(split?.get(1) ?: closing)
            if (next < 0) return null
            return "${syllable(was.first, was.middle, keep)}${syllable(next, vowel, 0)}"
        }
        if (was == null) return null
        val last = if (was.last == 0) LAST.indexOf(typed) else pair(LAST[was.last], typed)?.let { LAST.indexOf(it) } ?: -1
        return if (last > 0) syllable(was.first, was.middle, last).toString() else null
    }

    /** [c] with the letter typed last taken off again, or null when nothing of it would be left. */
    fun hangulBack(c: Char): String? {
        val was = parts(c) ?: return PARTS[c]?.substring(0, 1)
        if (was.last > 0) {
            val split = PARTS[LAST[was.last]]
            return syllable(was.first, was.middle, if (split == null) 0 else LAST.indexOf(split[0])).toString()
        }
        val split = PARTS[MIDDLE[was.middle]]
        return if (split == null) FIRST[was.first].toString()
        else syllable(was.first, MIDDLE.indexOf(split[0]), 0).toString()
    }

    // Vietnamese: a vowel is a letter, a mark that makes it another letter, and a tone
    private const val TONES = "\u0301\u0300\u0309\u0303\u0323"
    private const val TONE_KEYS = "sfrxj"
    private const val CIRCUMFLEX = '\u0302'
    private const val BREVE = '\u0306'
    private const val HORN = '\u031B'
    private const val VOWELS = "aeiouy"

    private class Letter(var base: Char, var mark: Char?, var tone: Char?) {
        val plain get() = base.lowercaseChar()
        val vowel get() = plain in VOWELS

        fun written(): String = when {
            plain == 'đ' -> base.toString()
            else -> Normalizer.normalize("$base${mark ?: ""}${tone ?: ""}", Normalizer.Form.NFC)
        }
    }

    private fun letter(c: Char): Letter {
        val all = Normalizer.normalize(c.toString(), Normalizer.Form.NFD)
        return Letter(all[0], all.drop(1).firstOrNull { it !in TONES }, all.drop(1).firstOrNull { it in TONES })
    }

    /** where the vowels of the syllable are; the u of "qu" and the i of "gi" belong to the consonant */
    private fun nucleus(word: List<Letter>): IntRange {
        var end = word.indexOfLast { it.vowel }
        if (end < 0) return IntRange.EMPTY
        var start = end
        while (start > 0 && word[start - 1].vowel) start--
        if (start in 1 until end) {
            val lead = word[start - 1].plain
            if (lead == 'q' && word[start].plain == 'u' || lead == 'g' && word[start].plain == 'i') start++
        }
        return start..end
    }

    /** which vowel carries the tone */
    private fun carrier(word: List<Letter>): Int {
        val at = nucleus(word)
        if (at.isEmpty()) return -1
        // a marked vowel takes it, the second of "ươ"
        at.lastOrNull { word[it].mark != null }?.let { return it }
        return when {
            at.first == at.last -> at.first
            at.last < word.lastIndex -> at.last // closed: toán
            at.last - at.first == 2 -> at.first + 1 // ngoài
            else -> at.first // hòa, của
        }
    }

    private fun moveTone(word: List<Letter>) {
        val tone = word.firstOrNull { it.tone != null }?.tone ?: return
        word.forEach { it.tone = null }
        word.getOrNull(carrier(word))?.tone = tone
    }

    private fun write(word: List<Letter>) = word.joinToString("") { it.written() }

    /**
     * What the word [word] becomes when [key] is typed at its end, or null when the key is just a letter.
     * Typing the same mark twice takes it back and leaves the letter.
     */
    fun telex(word: String, key: Char): String? {
        if (word.isEmpty() || !word.all { it.isLetter() }) return null
        val letters = word.map { letter(it) }
        val k = key.lowercaseChar()

        // đ
        if (k == 'd') {
            val at = if (letters.last().plain == 'd' || letters.last().plain == 'đ') letters.lastIndex
            else if (letters[0].plain == 'd' || letters[0].plain == 'đ') 0 else return null
            val d = letters[at]
            if (d.plain == 'đ') {
                d.base = if (d.base.isUpperCase()) 'D' else 'd'
                return write(letters) + key
            }
            d.base = if (d.base.isUpperCase()) 'Đ' else 'đ'
            return write(letters)
        }

        val at = nucleus(letters)
        if (at.isEmpty()) return null

        val tone = TONE_KEYS.indexOf(k)
        if (tone >= 0) {
            val mark = TONES[tone]
            val had = letters.firstOrNull { it.tone != null }?.tone
            letters.forEach { it.tone = null }
            if (had == mark) return write(letters) + key
            letters[carrier(letters)].tone = mark
            return write(letters)
        }
        if (k == 'z') {
            if (letters.none { it.tone != null }) return null
            letters.forEach { it.tone = null }
            return write(letters)
        }

        // â ê ô: the letter typed again
        if (k == 'a' || k == 'e' || k == 'o') {
            // the last such vowel of the syllable, so "caan" and "cana" both give "cân"
            val i = at.reversed().firstOrNull { letters[it].plain == k } ?: return null
            if (letters[i].mark == CIRCUMFLEX) {
                letters[i].mark = null
                return write(letters) + key
            }
            if (letters[i].mark != null) return null
            letters[i].mark = CIRCUMFLEX
            moveTone(letters)
            return write(letters)
        }

        // ă ơ ư
        if (k == 'w') {
            val pair = at.firstOrNull { it < at.last && letters[it].plain == 'u' && letters[it + 1].plain == 'o' }
            val targets = if (pair != null) listOf(pair, pair + 1) else {
                val i = at.reversed().firstOrNull { letters[it].plain == 'a' }
                    ?: at.reversed().firstOrNull { letters[it].plain == 'o' }
                    ?: at.reversed().firstOrNull { letters[it].plain == 'u' } ?: return null
                listOf(i)
            }
            fun wanted(l: Letter) = if (l.plain == 'a') BREVE else HORN
            if (targets.all { letters[it].mark == wanted(letters[it]) }) {
                targets.forEach { letters[it].mark = null }
                return write(letters) + key
            }
            targets.forEach { letters[it].mark = wanted(letters[it]) }
            moveTone(letters)
            return write(letters)
        }
        return null
    }
}
