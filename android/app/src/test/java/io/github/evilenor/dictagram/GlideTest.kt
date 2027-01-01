package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.cos
import kotlin.math.sin

/** A finger drawing words over the real layouts, on a screen 720 wide like the owner's phone. */
class GlideTest {
    private class Hand(code: String) {
        private val spots = ArrayList<Spot>()
        private val unit: Float
        private val glide: Glide
        private val language = code

        init {
            var narrow = 72f
            Layouts.rows(Layouts.board(code)).forEachIndexed { r, row ->
                val sum = row.sumOf { it.weight.toDouble() }.toFloat()
                val each = 720f / maxOf(sum, 10f)
                var x = (720f - sum * each) / 2
                for (key in row) {
                    if (Glide.letter(key)) {
                        spots.add(Spot(Glide.letters(key), x + key.weight * each / 2, r * 91f + 45f))
                        narrow = minOf(narrow, key.weight * each)
                    }
                    x += key.weight * each
                }
            }
            unit = narrow
            glide = Glide(spots, unit)
        }

        private fun spot(c: Char) = spots.firstOrNull { it.letters[0] == c } ?: spots.firstOrNull { c in it.letters }

        /** straight from letter to letter; [shake] keys of unsteadiness */
        fun draw(word: String, lexicon: Lexicon, shake: Float = 0f, learned: Learned = Learned()): List<String> {
            val way = word.mapNotNull { spot(it) }
            val x = ArrayList<Float>()
            val y = ArrayList<Float>()
            for (i in 1 until way.size) for (step in 0..8) {
                val t = step / 8f
                val n = x.size
                x.add(way[i - 1].x + (way[i].x - way[i - 1].x) * t + shake * unit * sin(n * 0.7f))
                y.add(way[i - 1].y + (way[i].y - way[i - 1].y) * t + shake * unit * cos(n * 0.9f))
            }
            return Stroke(glide, x.toFloatArray(), y.toFloatArray(), 0).words(lexicon, learned, language)
        }
    }

    private val english = Lexicon(mapOf(
        "the" to 5000000, "to" to 3000000, "that" to 1000000, "they" to 300000, "too" to 200000, "good" to 100000,
        "people" to 90000, "work" to 90000, "god" to 90000, "hello" to 80000, "help" to 70000, "here" to 60000,
        "world" to 50000, "top" to 40000, "word" to 40000, "hero" to 9000, "quick" to 5000, "keyboard" to 3000,
        "swipe" to 2000,
    ))

    private val words = listOf("the", "that", "they", "hello", "help", "here", "people", "quick", "keyboard", "swipe",
        "world", "work", "word", "good", "to", "top")

    @Test
    fun aDrawnWordComesFirst() {
        val hand = Hand("en")
        for (word in words) assertEquals(word, hand.draw(word, english).firstOrNull())
    }

    @Test
    fun anUnsteadyFingerIsStillRead() {
        val hand = Hand("en")
        for (word in words) assertEquals(word, hand.draw(word, english, shake = 0.2f).firstOrNull())
    }

    @Test
    fun wordsDrawnAlikeAreAllOffered() {
        val readings = Hand("en").draw("good", english)
        assertEquals("good", readings[0])
        assertTrue("god" in readings)
    }

    @Test
    fun aStrokeThatSpellsNothingGivesNothing() {
        assertEquals(emptyList<String>(), Hand("en").draw("qp", english))
    }

    @Test
    fun ownWordsAreDrawnToo() {
        val learned = Learned()
        learned.add("en", "", "zorlux", 2)
        assertEquals("zorlux", Hand("en").draw("zorlux", english, learned = learned).firstOrNull())
    }

    /** each language with its own letters: marks behind a long press, a half space, letters of its own */
    @Test
    fun everyLanguageOfTheKeyboardIsRead() {
        val lists = mapOf(
            "fa" to listOf("سلام", "کتاب", "کباب", "می\u200cشود", "پدر", "دختر", "خوب", "آب", "من"),
            "az" to listOf("salam", "gözəl", "necəsən", "sabah", "üçün"),
            "tr" to listOf("ışık", "işte", "güzel", "çok"),
            "ar" to listOf("مرحبا", "شكرا", "مدرسة", "إلى"),
            "ru" to listOf("привет", "ещё", "пока", "спасибо"),
            "uk" to listOf("привіт", "дякую", "їжак"),
            "de" to listOf("über", "schön", "danke"),
            "fr" to listOf("été", "bonjour", "garçon"),
            "es" to listOf("mañana", "gracias", "aquí"),
            "it" to listOf("perché", "grazie", "città"),
            "pt" to listOf("não", "obrigado", "você"),
        )
        for ((code, list) in lists) {
            val lexicon = Lexicon(list.associateWith { 1000 })
            val hand = Hand(code)
            for (word in list) assertEquals("$code $word", word, hand.draw(word, lexicon).firstOrNull())
        }
    }

    @Test
    fun englishGetsItsApostropheBack() {
        assertEquals("don't", Suggest.contracted("en", "dont"))
        assertEquals("dont", Suggest.contracted("de", "dont"))
    }
}
