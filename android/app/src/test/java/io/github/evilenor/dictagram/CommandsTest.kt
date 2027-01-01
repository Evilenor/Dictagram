package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Test

class CommandsTest {
    @Test fun theKeyboardsLanguageWinsASharedPhrase() {
        val mine = Commands.first("fa", listOf("en", "az", "fa"))
        assertEquals("fa", mine.first())
        // the later of two languages decides what a shared phrase writes
        assertEquals("en,az,fa", Commands.heard(mine))
    }

    @Test fun englishIsAlwaysHeard() {
        assertEquals("en", Commands.heard(emptyList()))
        assertEquals("en,tr", Commands.heard(listOf("tr")))
    }
}
