package io.github.evilenor.dictagram

import java.text.BreakIterator
import java.util.Locale

/* Subtitle lines and their translation. No Android code, so CI can unit test it. */

/** One subtitle line: when it is on screen (seconds, as the engine wrote them) and what it says. */
internal data class Line(val start: String, val end: String, val text: String)

internal fun unpackLines(packed: String): List<Line> = packed.split('\u001f').mapNotNull {
    val field = it.split('\u001e', limit = 3)
    if (field.size < 3) null else Line(field[0], field[1], field[2])
}

internal fun packLines(lines: List<Line>) =
    lines.joinToString("\u001f") { "${it.start}\u001e${it.end}\u001e${it.text}" }

private const val ENDS = ".!?\u2026\u061f\u06d4\u3002\uff01\uff1f\u0964\u0965\u0589\u1362"
private const val CLOSERS = "\"'\u201d\u2019\u00bb)]\u300d\u300f\uff09"

/** Thai, Lao, Burmese and Khmer: the system's word finder may know where their words end. */
private fun southeast(c: Char) = c in '\u0e00'..'\u0eff' || c in '\u1000'..'\u109f' || c in '\u1780'..'\u17ff'

/** Written without spaces between words: those, kana and Chinese characters. */
private fun spaceless(c: Char) = southeast(c) ||
    c in '\u3000'..'\u30ff' || c in '\u3400'..'\u9fff' || c in '\uf900'..'\ufaff' || c in '\uff00'..'\uffef'

/** Lines put together again: a space between them, none between characters written without one. */
internal fun joined(texts: List<String>): String {
    val all = StringBuilder()
    for (t in texts) {
        if (all.isNotEmpty() && t.isNotEmpty() && !(spaceless(all.last()) && spaceless(t.first()))) all.append(' ')
        all.append(t)
    }
    return all.toString()
}

/**
 * The lines that make up one sentence, translated together so that the translator sees a whole thought.
 * A sentence ends at its mark, at a pause of more than a second, or when it has grown very long.
 */
internal fun sentences(lines: List<Line>): List<IntRange> {
    val all = ArrayList<IntRange>()
    var from = 0
    var length = 0
    for ((i, line) in lines.withIndex()) {
        length += line.text.length
        val next = lines.getOrNull(i + 1)
        val ended = line.text.trimEnd { it in CLOSERS }.lastOrNull()?.let { it in ENDS } == true
        val pause = next != null && (next.start.toFloatOrNull() ?: 0f) - (line.end.toFloatOrNull() ?: 0f) > 1f
        if (next == null || ended || pause || length >= 240) {
            all.add(from..i)
            from = i + 1
            length = 0
        }
    }
    return all
}

/** Written before the letter they belong to: Thai and Lao front vowels, opening brackets and quotes. */
private fun opens(c: Char) = c in '\u0e40'..'\u0e44' || c in '\u0ec0'..'\u0ec4' ||
    c.category == CharCategory.START_PUNCTUATION || c.category == CharCategory.INITIAL_QUOTE_PUNCTUATION

/** Never at the start of a line: small kana, long-sound and repeat marks, vowels written after their consonant. */
private const val LEANS =
    "\u3041\u3043\u3045\u3047\u3049\u3063\u3083\u3085\u3087\u308e\u309d\u309e" +
        "\u30a1\u30a3\u30a5\u30a7\u30a9\u30c3\u30e3\u30e5\u30e7\u30ee\u30f5\u30f6\u30fc\u30fd\u30fe\u3005" +
        "\uff67\uff68\uff69\uff6a\uff6b\uff6c\uff6d\uff6e\uff6f\uff70" +
        "\u0e2f\u0e30\u0e32\u0e33\u0e45\u0e46\u0eaf\u0eb0\u0eb2\u0eb3\u0ebd\u0ec6\u17d7"

/** Whether a new line may begin at character [at] of a [word] written without spaces. */
private fun mayCut(word: String, at: Int): Boolean {
    val before = word[at - 1]
    val after = word[at]
    // a name or a number in Latin letters stays whole
    if (before.code < 128 && after.code < 128) return false
    // what takes the next letter with it: Khmer and Burmese write that one underneath
    if (opens(before) || before == '\u17d2' || before == '\u1039' || before.isHighSurrogate()) return false
    // a Burmese consonant that only closes the syllable before it carries the mark U+103A
    if (after in LEANS || after.isLowSurrogate() || word.getOrNull(at + 1) == '\u103a') return false
    return when (after.category) {
        CharCategory.NON_SPACING_MARK, CharCategory.COMBINING_SPACING_MARK, CharCategory.ENCLOSING_MARK -> false
        else -> after.isLetterOrDigit() || after.isHighSurrogate() || opens(after)
    }
}

/** A word written without spaces, cut into what may stand alone. */
private fun breakable(word: String): List<String> {
    var cuts = (1 until word.length).filter { mayCut(word, it) }
    if (word.any(::southeast)) {
        // the word finder knows these scripts by dictionary; where it knows none, any letter will do
        val finder = BreakIterator.getWordInstance(Locale("th"))
        finder.setText(word)
        val ends = generateSequence(finder.first()) { finder.next().takeIf { it != BreakIterator.DONE } }.toHashSet()
        val known = cuts.filter { it in ends }
        if (known.isNotEmpty()) cuts = known
    }
    return (listOf(0) + cuts + word.length).zipWithNext { from, to -> word.substring(from, to) }
}

/** [text] cut into as many parts as there are [weights], each about as long as its share, between words. */
internal fun spread(text: String, weights: List<Int>): List<String> {
    if (weights.isEmpty()) return emptyList()
    // each piece, and whether a space came before it
    val pieces = ArrayList<Pair<String, Boolean>>()
    for (word in text.split(' ', '\n').filter { it.isNotEmpty() }) {
        val cut = if (word.any(::spaceless)) breakable(word) else listOf(word)
        cut.forEachIndexed { i, piece -> pieces.add(piece to (i == 0)) }
    }
    val parts = List(weights.size) { StringBuilder() }
    val long = pieces.sumOf { it.first.length }.coerceAtLeast(1)
    val all = weights.sum().coerceAtLeast(1)
    var done = 0
    var part = 0
    var reach = weights[0]
    for ((piece, spaced) in pieces) {
        val middle = (done + piece.length / 2.0) / long
        while (part < weights.size - 1 && middle > reach.toDouble() / all) reach += weights[++part]
        if (spaced && parts[part].isNotEmpty()) parts[part].append(' ')
        parts[part].append(piece)
        done += piece.length
    }
    return parts.map { it.toString() }
}

/**
 * A sentence's [lines] with its translation [said] added: each line keeps its time and carries its own
 * words above its share ("own\nshare"). A line that gets no share is folded into its neighbour.
 */
internal fun retell(lines: List<Line>, said: String): List<Line> {
    val shares = spread(said, lines.map { it.text.length.coerceAtLeast(1) })
    class Told(val start: String, var end: String, val own: ArrayList<String>, val share: String)
    val told = ArrayList<Told>()
    val waiting = ArrayList<Line>() // those before the first share
    for ((line, share) in lines.zip(shares)) {
        if (share.isNotEmpty()) {
            val own = ArrayList(waiting.map { it.text })
            own.add(line.text)
            told.add(Told(waiting.firstOrNull()?.start ?: line.start, line.end, own, share))
            waiting.clear()
        } else if (told.isEmpty()) {
            waiting.add(line)
        } else {
            told.last().end = line.end
            told.last().own.add(line.text)
        }
    }
    // nothing came back: the lines stay as they were
    if (told.isEmpty()) return lines
    return told.map { Line(it.start, it.end, "${joined(it.own)}\n${it.share}") }
}

/** The translation alone, of lines that [retell] made; a line left as it was stays. */
internal fun saidOnly(packed: String) =
    packLines(unpackLines(packed).map { it.copy(text = it.text.substringAfter('\n')) })
