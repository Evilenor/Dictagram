package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class LanguagesTest {
    @Test fun tellsTheLanguageOfTypedText() {
        assertEquals("fa", Languages.guess("سلام، حالت چطوره؟"))
        assertEquals("fa", Languages.guess("این کیبورد خیلی خوبه"))
        assertEquals("ar", Languages.guess("مرحبا كيف حالك"))
        assertEquals("en", Languages.guess("hello my friend"))
        assertEquals("tr", Languages.guess("nasılsın"))
        assertEquals("az", Languages.guess("necəsən"))
        assertEquals("fr", Languages.guess("bonjour", "fr"))
        assertEquals("en", Languages.guess("hello", "fa"))
        assertEquals("uk", Languages.guess("привіт"))
        assertEquals("ja", Languages.guess("今日はいい天気"))
        assertEquals("", Languages.guess("123 !?"))
    }

    @Test fun picksADirection() {
        assertEquals("en", Languages.other("fa", "en"))
        assertEquals("fa", Languages.other("en", "en"))
        assertEquals("fa", Languages.other("en", ""))
        assertEquals("en", Languages.other("fa", ""))
    }

    @Test fun saysHowATranslationShouldSound() {
        assertEquals(0, Languages.mask("fa", "", "", "", 0))
        assertEquals(1 or 8 or 4 or 128, Languages.mask("es", "f", "many", "formal", 1))
        // a form the language does not have falls back to one it has
        assertEquals(32 or 64 or 2 or 128, Languages.mask("fr", "m", "m", "informal", 9))
        assertEquals(0, Languages.mask("fa", "", "", "", 3))
    }

    @Test fun everyNeededFileIsPublished() {
        val names = TRANSLATE_PACKS.map { it.name }.toSet()
        assertTrue(names.containsAll(Languages.needed("fa", "en")))
        assertTrue(names.containsAll(Languages.needed("en", "fa")))
        assertEquals(1 + 82 * 3, names.size)
    }
}
