package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Test

class TranslationTest {
    // what the speech models for Persian, English and Turkish can hear between them
    private val heard = listOf("en", "ru", "uk", "fa", "tr", "az")

    @Test
    fun theKeyboardSaysWhoseWordsAreTranslated() {
        assertEquals(listOf("fa"), spokenFrom("en", listOf("en", "fa"), heard))
        assertEquals(listOf("en"), spokenFrom("fa", listOf("en", "fa"), heard))
    }

    @Test
    fun aKeyboardWithOnlyTheTargetFallsBackToWhatCanBeHeard() {
        assertEquals(listOf("fa", "tr"), spokenFrom("en", listOf("en"), listOf("en", "fa", "tr")))
    }

    @Test
    fun namesReadLikeASentence() {
        assertEquals("", listed(emptyList()))
        assertEquals("Persian", listed(listOf("Persian")))
        assertEquals("Russian, Ukrainian and Azerbaijani", listed(listOf("Russian", "Ukrainian", "Azerbaijani")))
    }
}
