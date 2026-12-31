package io.github.evilenor.dictagram

import java.text.Normalizer
import kotlin.math.hypot
import kotlin.math.ln
import kotlin.math.sqrt

// Swipe typing: a word is drawn through its letters without lifting the finger. No Android code here, so CI can
// unit test it, and nothing in it knows any one language: the letters and their places come from the layout,
// the words from that language's list.

/** A letter key as the finger meets it: where its middle is, and all it can write, its own letter first. */
class Spot(val letters: String, val x: Float, val y: Float)

/** [unit] is the width of one letter key: every distance is measured in it, so any screen reads the same. */
class Glide(spots: List<Spot>, private val unit: Float) {
    private val keyX = FloatArray(spots.size) { spots[it].x / unit }
    private val keyY = FloatArray(spots.size) { spots[it].y / unit }
    /** letter -> its key, [SKIP] for signs that are not drawn, [NONE] for what this layout cannot write */
    private val home = HashMap<Char, Int>()

    init {
        // a letter with a key of its own wins over the same letter behind a long press
        spots.forEachIndexed { i, s -> home[s.letters[0]] = i }
        spots.forEachIndexed { i, s -> for (c in s.letters) if (c !in home) home[c] = i }
    }

    private fun key(c: Char): Int = home[c] ?: run {
        val found = if (c == '\u200c' || c == '\'' || c == '’' || c == '-' ||
            Character.getType(c) == Character.NON_SPACING_MARK.toInt()) SKIP
        // a letter with a mark that no key offers is drawn through its bare letter
        else home[Normalizer.normalize(c.toString(), Normalizer.Form.NFD)[0]] ?: NONE
        home[c] = found
        found
    }

    /**
     * The words the finger may have drawn through the first [count] points of [px], [py], the likeliest first.
     * The person's own words count like those of the list.
     */
    fun words(lexicon: Lexicon, learned: Learned, language: String, px: FloatArray, py: FloatArray, count: Int,
        most: Int = 3): List<String> {
        if (count < 2 || keyX.isEmpty()) return emptyList()
        val rawX = FloatArray(count) { px[it] / unit }
        val rawY = FloatArray(count) { py[it] / unit }
        val drawnX = FloatArray(POINTS)
        val drawnY = FloatArray(POINTS)
        val long = resample(rawX, rawY, count, drawnX, drawnY)
        val keys = IntArray(LONGEST)
        val wayX = FloatArray(LONGEST)
        val wayY = FloatArray(LONGEST)
        val idealX = FloatArray(POINTS)
        val idealY = FloatArray(POINTS)
        val cost = FloatArray(POINTS)
        val best = ArrayList<Pair<String, Float>>(most + 1)

        fun off(key: Int, x: Float, y: Float) = hypot(keyX[key] - x, keyY[key] - y)

        fun see(word: String, share: Float) {
            if (word.length > LONGEST) return
            // the two ends first: they rule most words out at once
            var first = NONE
            for (c in word) { first = key(c); if (first != SKIP) break }
            if (first < 0) return
            val began = off(first, rawX[0], rawY[0])
            if (began > REACH) return
            var last = NONE
            for (i in word.length - 1 downTo 0) { last = key(word[i]); if (last != SKIP) break }
            if (last < 0) return
            val ended = off(last, rawX[count - 1], rawY[count - 1])
            if (ended > REACH) return
            var n = 0
            for (c in word) {
                val k = key(c)
                if (k == NONE) return
                if (k != SKIP && (n == 0 || keys[n - 1] != k)) keys[n++] = k
            }
            if (n < 2) return
            var ideal = 0f
            for (i in 0 until n) {
                wayX[i] = keyX[keys[i]]
                wayY[i] = keyY[keys[i]]
                if (i > 0) ideal += hypot(wayX[i] - wayX[i - 1], wayY[i] - wayY[i - 1])
            }
            if (long > ideal * 1.4f + 2f || long < ideal * 0.6f - 1f) return

            // every letter must be passed, in the order of the word: the cheapest way to do that along the stroke
            for (i in 0 until n) {
                var before = Float.MAX_VALUE
                var near = Float.MAX_VALUE
                for (j in 0 until POINTS) {
                    val dx = drawnX[j] - wayX[i]
                    val dy = drawnY[j] - wayY[i]
                    val d = dx * dx + dy * dy
                    if (d < near) near = d
                    if (i == 0) cost[j] = d else {
                        before = minOf(before, cost[j])
                        cost[j] = d + before
                    }
                }
                // a letter the finger never came close to was not meant
                if (near > MISS * MISS) return
            }
            var passed = Float.MAX_VALUE
            for (v in cost) if (v < passed) passed = v
            val missed = sqrt(passed / n)

            // and the whole stroke must look like the word's own line, which rules out longer detours
            resample(wayX, wayY, n, idealX, idealY)
            var apart = 0f
            for (j in 0 until POINTS) apart += hypot(drawnX[j] - idealX[j], drawnY[j] - idealY[j])
            apart /= POINTS

            val shape = apart / 0.55f
            val pass = missed / 0.4f
            // where a finger begins and lifts says the most: a neighbouring end is another word
            val ends = (began * began + ended * ended) / (0.65f * 0.65f)
            val score = -shape * shape - pass * pass - ends + 0.35f * ln(share + 1e-9f) +
                0.5f * ln(1f + learned.count(language, word))
            val same = best.indexOfFirst { it.first == word }
            if (same >= 0) return
            val at = best.indexOfFirst { it.second < score }
            if (at >= 0) best.add(at, word to score) else if (best.size < most) best.add(word to score)
            if (best.size > most) best.removeAt(best.size - 1)
        }

        lexicon.each { word, share -> see(word, share) }
        // the person's own words that the list does not have
        for (word in learned.starting(language, "")) if (lexicon.share(word) == 0f) see(word, 2e-5f)
        return best.map { it.first }
    }

    /** Fills [outX], [outY] with points evenly apart along a line of [count] points; returns its length. */
    private fun resample(x: FloatArray, y: FloatArray, count: Int, outX: FloatArray, outY: FloatArray): Float {
        var all = 0f
        for (i in 1 until count) all += hypot(x[i] - x[i - 1], y[i] - y[i - 1])
        val step = all / (outX.size - 1)
        var i = 1
        var done = 0f
        for (n in outX.indices) {
            val want = step * n
            var piece = hypot(x[i] - x[i - 1], y[i] - y[i - 1])
            while (i < count - 1 && done + piece < want) {
                done += piece
                i++
                piece = hypot(x[i] - x[i - 1], y[i] - y[i - 1])
            }
            val t = if (piece > 0f) ((want - done) / piece).coerceIn(0f, 1f) else 0f
            outX[n] = x[i - 1] + (x[i] - x[i - 1]) * t
            outY[n] = y[i - 1] + (y[i] - y[i - 1]) * t
        }
        return all
    }

    companion object {
        private const val SKIP = -1
        private const val NONE = -2
        private const val POINTS = 48
        private const val LONGEST = 32
        /** how far from a word's first and last key the finger may start and end, in keys */
        private const val REACH = 1.3f
        /** how far the stroke may pass from a letter of the word */
        private const val MISS = 1.2f

        /** a key the finger can draw through: one letter of any script, or a vowel sign with a key of its own */
        fun letter(key: Key) = key.act == Act.TEXT && key.label.length == 1 &&
            (key.label[0].isLetter() || Suggest.mark(key.label[0]))

        /** all a letter key writes: its letter, then the letters behind its long press */
        fun letters(key: Key): String {
            // signs behind a sign belong to it; signs behind a letter are extras no word needs to pass through
            val signs = Suggest.mark(key.label[0])
            return key.label + key.more.filter { it.length == 1 && (it[0].isLetter() || signs && Suggest.mark(it[0])) }
                .joinToString("")
        }
    }
}

/** One stroke of the finger over the letters, ready to be read; [shift] is how shift was when it was drawn. */
class Stroke(private val glide: Glide, private val x: FloatArray, private val y: FloatArray, val shift: Int) {
    fun words(lexicon: Lexicon, learned: Learned, language: String) =
        glide.words(lexicon, learned, language, x, y, x.size)
}
