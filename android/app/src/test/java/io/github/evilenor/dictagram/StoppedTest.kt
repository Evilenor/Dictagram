package io.github.evilenor.dictagram

import java.io.IOException
import java.net.UnknownHostException
import javax.net.ssl.SSLException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class StoppedTest {
    private val room = 5_000_000_000L

    @Test
    fun aKnownCauseIsNamedAndTheDownloadGoesOn() {
        assertEquals("No internet connection. It continues where it was.", Stopped.reason(UnknownHostException("x"), room))
        assertEquals("The server answered HTTP 404. It continues where it was.",
            Stopped.reason(IOException("HTTP 404"), room))
        assertEquals("No secure connection. Check the phone's date and time. It continues where it was.",
            Stopped.reason(SSLException("bad"), room))
    }

    @Test
    fun aFullPhoneIsSaidBeforeAnythingElse() {
        val full = "The phone is out of space. Free some first. It continues where it was."
        assertEquals(full, Stopped.reason(IOException("write failed: ENOSPC (No space left on device)"), room))
        assertEquals(full, Stopped.reason(IOException("broken pipe"), 1_000_000))
    }

    @Test
    fun aDamagedFileStartsOver() {
        // thrown away, so neither "continues" nor, on a full phone, "free some"
        assertEquals("The file arrived damaged. Try again.", Stopped.reason(IOException("checksum mismatch"), 1_000))
    }

    @Test
    fun anUnknownCauseIsNotGuessed() {
        assertNull(Stopped.cause(IOException("incomplete"), room))
        assertEquals("The download stopped. It continues where it was.", Stopped.reason(IOException("incomplete"), room))
        assertEquals("The download stopped. Try again", Stopped.brief("never-noted"))
    }

    @Test
    fun theKeyboardShowsTheFirstSentence() {
        Stopped.note("emoji:xx", UnknownHostException("x"), room)
        assertEquals("No internet connection. Try again", Stopped.brief("emoji:xx"))
        Stopped.note("emoji:yy", IOException("checksum mismatch"), room)
        assertEquals("The file arrived damaged. Try again", Stopped.brief("emoji:yy"))
    }
}
