package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream

class KeptTest {
    // longer than the 65535 bytes that writeUTF would stop at
    private val long = "0.0\u001e1.5\u001eسلام دنیا\u001ehello\u001f".repeat(4000)
    private val kept = Kept(true, "گفتگو.mp4", "12:00 of 45:00", "fa", long, "", "standard", long, "en", long, 5)

    private fun bytes() = ByteArrayOutputStream().also { kept.write(it) }.toByteArray()

    @Test fun comesBackAsItWas() = assertEquals(kept, Kept.read(ByteArrayInputStream(bytes())))

    @Test fun halfAFileIsNothing() {
        val all = bytes()
        assertNull(Kept.read(ByteArrayInputStream(all.copyOf(all.size / 2))))
        assertNull(Kept.read(ByteArrayInputStream(ByteArray(0))))
    }

    @Test fun anotherKindOfFileIsNothing() =
        assertNull(Kept.read(ByteArrayInputStream("not a transcript at all".toByteArray())))

    @Test fun aDamagedLengthIsRefused() {
        val all = bytes()
        // the first length sits after the version, the flag and the mask
        for (i in 9..12) all[i] = 0x7f
        assertNull(Kept.read(ByteArrayInputStream(all)))
    }
}
