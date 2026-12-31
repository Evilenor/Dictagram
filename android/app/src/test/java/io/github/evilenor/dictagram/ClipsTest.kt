package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ClipsTest {
    private fun texts(list: List<Clip>) = list.map { it.text }

    private fun of(vararg texts: String) =
        texts.foldIndexed(emptyList<Clip>()) { i, list, text -> ClipRules.add(list, text, 1000L + i) }

    @Test
    fun theNewestComesFirstAndACopyIsListedOnce() {
        assertEquals(listOf("one", "two"), texts(of("one", "two", "one")))
    }

    @Test
    fun pinnedOnesStayAboveAndKeepTheirPinWhenCopiedAgain() {
        var list = ClipRules.pin(of("kept", "newer"), "kept", 2000)
        assertEquals(listOf("kept", "newer"), texts(list))
        list = ClipRules.add(list, "newest", 3000)
        assertEquals(listOf("kept", "newest", "newer"), texts(list))
        list = ClipRules.add(list, "kept", 4000)
        assertTrue(list.first().pinned)
    }

    @Test
    fun unpinnedOnesExpireAndPinnedOnesDoNot() {
        val list = ClipRules.pin(of("kept", "gone"), "kept", 1000)
        assertEquals(listOf("kept"), texts(ClipRules.prune(list, 1000 + 3_600_001, 3_600_000)))
        assertEquals(2, ClipRules.prune(list, Long.MAX_VALUE, 0).size)
    }

    @Test
    fun unpinningStartsTheTimeAgain() {
        val pinned = ClipRules.pin(of("text"), "text", 1000)
        val loose = ClipRules.pin(pinned, "text", 10_000_000)
        assertEquals(1, ClipRules.prune(loose, 10_000_001, 3_600_000).size)
    }

    @Test
    fun onlySoManyUnpinnedOnesAreKept() {
        var list = ClipRules.pin(of("kept"), "kept", 500)
        for (i in 1..ClipRules.MOST + 5) list = ClipRules.add(list, "copy $i", 1000L + i)
        assertEquals(ClipRules.MOST + 1, list.size)
        assertEquals("kept", list.first().text)
        assertEquals("copy 6", list.last().text)
    }

    @Test
    fun aPictureStaysAPictureWhenPinnedOrCopiedAgain() {
        var list = ClipRules.add(emptyList(), "ab.png", 1, true)
        list = ClipRules.pin(list, "ab.png", 2)
        list = ClipRules.add(list, "ab.png", 3, true)
        assertTrue(list.single().pic && list.single().pinned)
    }

    @Test
    fun pinnedOnesHaveNoLimit() {
        var list = emptyList<Clip>()
        for (i in 1..500) list = ClipRules.pin(ClipRules.add(list, "pin $i", i.toLong()), "pin $i", i.toLong())
        assertEquals(500, list.size)
    }

    @Test
    fun blankAndVeryLongTextsAreLeftOut() {
        assertTrue(ClipRules.add(emptyList(), "  \n ", 1).isEmpty())
        assertTrue(ClipRules.add(emptyList(), "a".repeat(ClipRules.LONGEST + 1), 1).isEmpty())
    }
}
