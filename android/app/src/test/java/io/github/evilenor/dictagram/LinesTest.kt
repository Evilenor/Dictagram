package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Test

class LinesTest {
    @Test
    fun chipsThatFitStayOnOneLine() {
        assertEquals(listOf(0), lineStarts(listOf(100, 100, 100), 330, 10))
        assertEquals(emptyList<Int>(), lineStarts(emptyList(), 330, 10))
    }

    @Test
    fun aLoneLastChipTakesItsNeighbourAlong() {
        // "As phone, Light, Medium, Strong" as the A20 measures them
        assertEquals(listOf(0, 2), lineStarts(listOf(161, 105, 147, 130), 529, 14))
    }

    @Test
    fun theNeighbourStaysWhenItCannotBeSpared() {
        assertEquals(listOf(0, 2), lineStarts(listOf(200, 200, 200), 420, 10))
        assertEquals(listOf(0, 3), lineStarts(listOf(100, 100, 300, 300), 530, 10))
    }
}
