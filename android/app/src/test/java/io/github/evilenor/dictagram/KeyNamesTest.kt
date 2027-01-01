package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Test

class KeyNamesTest {
    private fun of(act: Act, label: String = "", written: String = label, shift: Int = 0, side: Int = 0) =
        KeyNames.of(act, label, written, "Persian", shift, false, 0, side, "send")

    @Test
    fun aKeySaysWhatItWritesAndSignsWithoutASoundHaveNames() {
        assertEquals("A", of(Act.TEXT, "a", "A"))
        assertEquals("Half space", of(Act.TEXT, "zwnj"))
        assertEquals("Tatweel", of(Act.TEXT, "\u0640"))
        assertEquals("arabic fatha", of(Act.TEXT, "\u064e"))
    }

    @Test
    fun theOtherKeysSayWhatTheyDo() {
        assertEquals("Space, Persian", of(Act.SPACE, "space"))
        assertEquals("Caps lock on", of(Act.SHIFT, shift = 2))
        assertEquals("Send", of(Act.ENTER))
        assertEquals("One-handed keyboard", of(Act.HAND, "onehand"))
        assertEquals("Full width keyboard", of(Act.HAND, "onehand", side = 1))
        assertEquals("Paste hello", of(Act.CLIP, "hello"))
    }

    @Test
    fun thePopupsButtonsFollowWhatItIsDoing() {
        fun button(which: Int, stopped: Boolean = false, paused: Boolean = false, into: String = "") =
            KeyNames.button(which, "Persian", stopped, paused, false, into)
        assertEquals("Dictation language, Persian", button(1))
        assertEquals("Done, insert the text", button(2))
        assertEquals("Close", button(2, stopped = true))
        assertEquals("Resume", button(4, paused = true))
        assertEquals("Translation off", button(6))
        assertEquals("Translating into English", button(6, into = "English"))
    }
}
