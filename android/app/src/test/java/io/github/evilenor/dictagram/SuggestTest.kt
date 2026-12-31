package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SuggestTest {
    private fun lexicon(language: String, list: String) =
        Lexicon(Suggest.parse(language, list.trimIndent().lineSequence()), Suggest.neighbours(Layouts.board(language)))

    private val english = lexicon("en", """
        the 5000000
        he 900000
        hello 80000
        help 70000
        here 60000
        hell 20000
        their 15000
        don 9000
        its 8000
        ill 3000
    """)

    private fun offer(typed: String, words: Lexicon = english, language: String = "en", learned: Learned = Learned()) =
        Suggest.offer(words, learned, language, typed)

    private fun fix(typed: String, words: Lexicon = english, language: String = "en", learned: Learned = Learned()) =
        Suggest.fix(words, learned, language, typed)

    @Test
    fun completes_the_most_used_first_and_keeps_what_was_typed() {
        val found = offer("hel")
        assertEquals("hello", found[0])
        assertEquals("hel", found[1])
        assertEquals("help", found[2])
    }

    @Test
    fun a_known_word_stays_in_the_middle() {
        assertEquals("he", offer("he")[0])
        assertNull(fix("he"))
    }

    @Test
    fun slips_are_caught() {
        assertEquals("the", offer("teh")[0])
        assertEquals("the", fix("teh"))
        assertEquals("hello", fix("helo"))
        assertEquals("Hello", fix("Helo"))
    }

    @Test
    fun short_unknown_and_shouted_words_are_left_alone() {
        assertNull(fix("qz"))
        assertNull(fix("qzxv"))
        assertNull(fix("HELO"))
        assertNull(fix("iPhone"))
    }

    @Test
    fun english_apostrophes_and_the_lone_i() {
        assertEquals("don't", fix("dont"))
        assertEquals("I", fix("i"))
        assertEquals("I'm", fix("im"))
        assertEquals("Don't", offer("Dont")[0])
        assertNull(fix("its"))
        assertNull(fix("ill"))
    }

    @Test
    fun capitals_follow_what_was_typed() {
        assertEquals("Hello", offer("Hel")[0])
        assertEquals("HELLO", offer("HEL")[0])
    }

    @Test
    fun azerbaijani_without_its_marks() {
        val words = lexicon("az", """
            özüm 5000
            və 900000
            üçün 400000
            su 3000
        """)
        assertEquals("özüm", offer("ozum", words, "az")[0])
        assertEquals("üçün", fix("ucun", words, "az"))
        assertEquals("və", fix("ve", words, "az"))
        assertNull(fix("su", words, "az"))
    }

    @Test
    fun persian_half_space_madda_and_arabic_letters() {
        val words = lexicon("fa", """
            می‌خوام 4000
            آب 3000
            اين 9000
            ، 100000
        """)
        assertEquals("می‌خوام", offer("میخوام", words, "fa")[0])
        assertEquals("آب", offer("اب", words, "fa")[0])
        // the list's Arabic ye is the Persian one on the keyboard
        assertTrue(words.share("این") > 0f)
        assertEquals(3, words.size)
    }

    @Test
    fun own_words_are_learned_after_the_second_time() {
        val learned = Learned()
        learned.add("en", "", "evilenor")
        assertEquals(listOf("evil"), offer("evil", learned = learned))
        learned.add("en", "hello", "evilenor")
        assertEquals("evilenor", offer("evil", learned = learned)[0])
        assertNull(fix("evilenor", learned = learned))
    }

    @Test
    fun the_next_word_and_the_file_it_is_kept_in() {
        val learned = Learned()
        learned.add("en", "good", "morning")
        assertEquals(emptyList<String>(), learned.after("en", "good"))
        learned.add("en", "good", "morning")
        learned.add("en", "good", "night", 3)
        assertEquals(listOf("night", "morning"), learned.after("en", "good"))
        val copy = Learned().apply { read(learned.dump()) }
        assertEquals(listOf("night", "morning"), copy.after("en", "good"))
        assertEquals(2, copy.count("en", "morning"))
        copy.clear()
        assertEquals(0, copy.count("en", "morning"))
    }

    @Test
    fun a_full_memory_still_takes_new_words() {
        val learned = Learned()
        repeat(6100) { learned.add("en", "", "word$it", 2) }
        learned.add("en", "", "newest")
        learned.add("en", "", "newest")
        assertEquals(2, learned.count("en", "newest"))
    }

    @Test
    fun a_list_is_read_the_way_the_keyboard_writes() {
        fun words(language: String, list: String) = Suggest.parse(language, list.lineSequence()).keys
        // Icelandic read with the wrong code page, Romanian cedillas, Serbian in Latin letters
        assertEquals(setOf("það", "því"), words("is", "ūađ 5\nūví 4"))
        assertEquals(setOf("și"), words("ro", "şi 5"))
        assertEquals(setOf("шта", "љубав", "џеп"), words("sr", "šta 5\nljubav 4\ndžep 3\nwindows 2"))
        assertEquals(setOf("ഞാൻ"), words("ml", "ഞാന്\u200d 5"))
        assertEquals(setOf("istanbul"), words("tr", "İstanbul 5"))
        assertEquals(setOf("được"), words("vi", "đu\u031bo\u031b\u0323c 5"))
    }

    @Test
    fun words_the_keyboard_cannot_write_are_not_offered() {
        fun words(language: String, list: String) = Suggest.parse(language, list.lineSequence()).keys
        // English in a Sinhala list, Russian in a Ukrainian one
        assertEquals(setOf("මම"), words("si", "the 9\nමම 5"))
        assertEquals(setOf("ти"), words("uk", "ты 9\nти 5"))
        // accents behind a long press are all there
        assertEquals(setOf("cœur", "garçon"), words("fr", "cœur 5\ngarçon 4"))
        assertEquals(setOf("straße"), words("de", "straße 5"))
        assertEquals(setOf("don't"), words("en", "don't 5"))
        assertEquals(setOf("می‌خوام"), words("fa", "می‌خوام 5"))
        assertEquals(setOf("한글"), words("ko", "한글 5\nabc 4"))
    }

    @Test
    fun the_word_at_the_cursor() {
        assertEquals("wor", Suggest.word("hello wor"))
        assertEquals("می‌خو", Suggest.word("من می‌خو"))
        assertEquals("", Suggest.word("hello "))
        assertEquals("", Suggest.word("a4b"))
        assertEquals("don't", Suggest.word("\"don't"))
        assertEquals("hello", Suggest.previous("hello wor"))
        assertEquals("hello", Suggest.previous("hello "))
        assertEquals("", Suggest.previous("hello. "))
    }
}
