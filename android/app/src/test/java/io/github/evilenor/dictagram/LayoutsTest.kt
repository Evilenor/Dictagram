package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class LayoutsTest {
    private val all = listOf(Layouts.english(), Layouts.persian()) +
        listOf(0, 1).flatMap { listOf(Layouts.symbols(it, false), Layouts.symbols(it, true)) }

    private fun reachable(rows: List<List<Key>>) =
        rows.flatten().filter { it.act == Act.TEXT }.flatMap { listOf(it.out) + it.more }.toSet()

    @Test
    fun everyPersianLetterIsOnAKeyOrALongPress() {
        val keys = reachable(Layouts.persian())
        for (letter in "آاأإبپتثجچحخدذرزژسشصضطظعغفقکگلمنوؤهةیئء") assertTrue("missing $letter", "$letter" in keys)
    }

    @Test
    fun everyEnglishLetterHasAKey() {
        val keys = reachable(Layouts.english())
        for (letter in 'a'..'z') assertTrue("missing $letter", "$letter" in keys)
    }

    @Test
    fun rowsAreTenWideExceptTheNineLetterRow() {
        for (rows in all) for (row in rows) {
            val width = row.sumOf { it.weight.toDouble() }
            assertTrue(row.joinToString { it.label }, width == 10.0 || (width == 9.0 && row.first().label == "a"))
        }
    }

    @Test
    fun slidingFromDeleteTakesWholeWords() {
        assertEquals(5, Layouts.wordsLength("one two three", 1))
        assertEquals(10, Layouts.wordsLength("one two three ", 2))
        assertEquals(3, Layouts.wordsLength("one", 4))
        assertEquals(0, Layouts.wordsLength("one", 0))
    }
}
