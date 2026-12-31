package io.github.evilenor.dictagram

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder

class HistoryTest {
    @get:Rule
    val folder = TemporaryFolder()

    /** newest first, as History keeps them */
    private fun entry(text: String, audio: String = "", star: Boolean = false) = Entry(0, "en", text, star, audio)

    @Test
    fun onlyTheNewestRecordingsAreKeptAndStarredOnesKeepTheirs() {
        val list = mutableListOf(entry("a", "a.wav"), entry("b", "b.wav", true), entry("c", "c.wav"), entry("d", "d.wav"))
        assertEquals(listOf("d.wav"), trimHistory(list, 500, 2))
        assertEquals(listOf("a.wav", "b.wav", "c.wav", ""), list.map { it.audio })
        assertEquals(listOf("a", "b", "c", "d"), list.map { it.text })
    }

    @Test
    fun anEntryThatWasOnlyItsRecordingGoesWithIt() {
        val list = mutableListOf(entry("", "new.wav"), entry("", "old.wav"), entry("words", "older.wav"))
        assertEquals(listOf("old.wav", "older.wav"), trimHistory(list, 500, 1))
        assertEquals(listOf("", "words"), list.map { it.text })
    }

    @Test
    fun theOldestUnstarredEntriesGoFirstWithTheirSound() {
        val list = mutableListOf(entry("a", "a.wav"), entry("b", "b.wav"), entry("c", "c.wav", true), entry("d", "d.wav"))
        assertEquals(listOf("b.wav", "d.wav"), trimHistory(list, 1, 10))
        assertEquals(listOf("a", "c"), list.map { it.text })
    }

    @Test
    fun aRecordingIsAWavOfWhatWasHeard() {
        val file = File(folder.root, "recordings/one.wav")
        val tape = Tape(file)
        val heard = ShortArray(Tape.RATE) { (it % 100).toShort() }
        tape.write(heard, heard.size)
        tape.write(heard, Tape.RATE / 2)
        assertEquals(file, tape.close())
        assertEquals(1500, Tape.millis(file))
        val bytes = ByteBuffer.wrap(file.readBytes()).order(ByteOrder.LITTLE_ENDIAN)
        assertEquals("RIFF", String(bytes.array(), 0, 4))
        assertEquals(bytes.capacity() - 8, bytes.getInt(4))
        assertEquals(Tape.RATE, bytes.getInt(24))
        assertEquals(bytes.capacity() - Tape.HEADER, bytes.getInt(40))
        val first = ShortArray(100)
        bytes.position(Tape.HEADER)
        bytes.asShortBuffer().get(first)
        assertArrayEquals(heard.copyOf(100), first)
    }

    @Test
    fun aClickTooShortToHoldAWordLeavesNoFile() {
        val file = File(folder.root, "short.wav")
        val tape = Tape(file)
        tape.write(ShortArray(1000), 1000)
        assertNull(tape.close())
        assertFalse(file.exists())
        assertNull(Tape(file).close())
    }

    @Test
    fun names() {
        // one name per millisecond, and never a path
        val name = Tape.name(1_700_000_000_123)
        assertEquals("yyyyMMdd-HHmmss-SSS.wav".length, name.length)
        assertFalse('/' in name || '\\' in name)
    }
}
