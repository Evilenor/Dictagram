package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Test

class SubtitleLinesTest {
    private fun packed(vararg lines: Triple<Int, Int, String>) =
        lines.joinToString("\u001f") { "${it.first}\u001e${it.second}\u001e${it.third}" }

    private val two = packed(Triple(0, 2, "one"), Triple(2, 4, "two"))

    @Test
    fun aFixedLineKeepsItsTimes() {
        assertEquals(packed(Triple(0, 2, "one"), Triple(2, 4, "deux")), correctCue(two, 1, " deux "))
    }

    @Test
    fun aBreakOrASeparatorInTheTextCannotSplitTheList() {
        assertEquals(packed(Triple(0, 2, "a b c d"), Triple(2, 4, "two")), correctCue(two, 0, "a\nb\u001ec\u001fd"))
    }

    @Test
    fun anEmptiedLineIsTakenOutButNeverTheLastOne() {
        val one = packed(Triple(2, 4, "two"))
        assertEquals(one, correctCue(two, 0, "  "))
        assertEquals(one, correctCue(one, 0, ""))
    }

    @Test
    fun aLineThatIsNotThereChangesNothing() {
        assertEquals(two, correctCue(two, 7, "x"))
        assertEquals("", correctCue("", 0, "x"))
    }
}