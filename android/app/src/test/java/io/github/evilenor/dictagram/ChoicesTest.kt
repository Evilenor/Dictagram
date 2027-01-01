package io.github.evilenor.dictagram

import android.view.inputmethod.EditorInfo
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ChoicesTest {
    @Test fun enterIsPressedOnlyWhereItSends() {
        assertTrue(sendsOnEnter(EditorInfo.IME_ACTION_SEND))
        assertTrue(sendsOnEnter(EditorInfo.IME_ACTION_SEARCH))
        assertTrue(sendsOnEnter(EditorInfo.IME_ACTION_GO))
        // a new line, the next box and closing the keyboard are not sending
        assertFalse(sendsOnEnter(EditorInfo.IME_ACTION_UNSPECIFIED))
        assertFalse(sendsOnEnter(EditorInfo.IME_ACTION_NEXT))
        assertFalse(sendsOnEnter(EditorInfo.IME_ACTION_DONE))
        assertFalse(sendsOnEnter(EditorInfo.IME_ACTION_SEND or EditorInfo.IME_FLAG_NO_ENTER_ACTION))
    }

    @Test fun thePanelComesInThreeSizes() {
        assertTrue(panelScale("small") < panelScale("normal"))
        assertTrue(panelScale("large") > panelScale("normal"))
        assertEquals(1f, panelScale("anything else"), 0f)
    }

    @Test fun resetNeverTurnsPrivacyBackOnNorForgetsTheSetup() {
        val stays = listOf("history", "keepAudio", "learn", "clipboard", "clipKeep", "autoUpdate",
            "appLanguage", "wizardDone", "boards", "board", "pinText", "pinCut", "emoji_recent")
        assertEquals(emptyList<String>(), stays.filter { it in RESETTABLE })
        assertEquals(RESETTABLE.size, RESETTABLE.toSet().size)
    }
}
