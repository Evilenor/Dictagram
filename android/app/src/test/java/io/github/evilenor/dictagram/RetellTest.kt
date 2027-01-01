package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class RetellTest {
    @Test fun packedLinesComeBackAsTheyWere() {
        val lines = listOf(Line("0.5", "1.25", "hi"), Line("1.5", "2", "own\nsaid"))
        assertEquals(lines, unpackLines(packLines(lines)))
        assertEquals(emptyList<Line>(), unpackLines(""))
    }

    @Test fun aSentenceEndsAtItsMarkAtAPauseOrAtTheEnd() {
        val lines = listOf(Line("0", "1", "Hello there"), Line("1.1", "2", "my \"friend.\""), Line("2.1", "3", "How are"),
            Line("4.5", "5", "you"), Line("5.1", "6", "doing"))
        assertEquals(listOf(0..1, 2..2, 3..4), sentences(lines))
        val marked = listOf(Line("0", "1", "حالت خوبه؟"), Line("1", "2", "आप कैसे हैं।"), Line("2", "3", "bye"))
        assertEquals(listOf(0..0, 1..1, 2..2), sentences(marked))
    }

    @Test fun aSentenceWithoutAnEndIsStillCutWhenItGrowsLong() {
        val long = List(4) { Line("$it", "${it + 1}", "a".repeat(100)) }
        assertEquals(listOf(0..2, 3..3), sentences(long))
    }

    @Test fun textsWrittenWithoutSpacesAreJoinedWithoutThem() {
        assertEquals("hello world", joined(listOf("hello", "world")))
        assertEquals("สวัสดีครับ world", joined(listOf("สวัสดี", "ครับ", "world")))
        assertEquals("今天天气", joined(listOf("今天", "天气")))
    }

    @Test fun aTextIsSharedOutBetweenWords() {
        assertEquals(listOf("one two", "three four"), spread("one two three four", listOf(1, 1)))
        assertEquals(listOf("", "hi", ""), spread("hi", listOf(5, 5, 5)))
        assertEquals(listOf("今天天气", "很好。"), spread("今天天气很好。", listOf(1, 1)))
        assertEquals(emptyList<String>(), spread("hi", emptyList()))
    }

    @Test fun noLineOfASpacelessLanguageStartsOrEndsInsideALetter() {
        val texts = listOf(
            "เก่งมากครับผมไปโรงเรียนแล้วกลับบ้าน", // Thai
            "ຂ້ອຍໄປໂຮງຮຽນແລ້ວກັບບ້ານ", // Lao
            "ខ្ញុំទៅសាលារៀនហើយត្រឡប់មកផ្ទះ", // Khmer
            "ကျွန်တော်ကျောင်းသွားပြီးအိမ်ပြန်မယ်", // Burmese
            "ちょっとまってください。コーヒーを「のむ」時間です。", // Japanese
        )
        val marks = setOf(CharCategory.NON_SPACING_MARK, CharCategory.COMBINING_SPACING_MARK)
        for (text in texts) for (n in 2..8) {
            val parts = spread(text, List(n) { 1 }).filter { it.isNotEmpty() }
            assertEquals(text, parts.joinToString(""))
            assertTrue(text, parts.size > 1)
            for (part in parts) {
                assertFalse(part, part.first().category in marks)
                assertFalse(part, part.first() in "ะาำๆະາຳໆょっゃゅー。」")
                assertFalse(part, part.last() in "เแโใไເແໂໃໄ「\u17d2\u1039")
            }
        }
    }

    @Test fun aTranslationIsSpreadOverItsLinesAndEachKeepsItsTime() {
        val lines = listOf(Line("0.0", "1.0", "one two"), Line("1.0", "2.0", "three four"))
        val told = retell(lines, "yek do se chahar")
        assertEquals(listOf(Line("0.0", "1.0", "one two\nyek do"), Line("1.0", "2.0", "three four\nse chahar")), told)
        assertEquals(listOf(Line("0.0", "1.0", "yek do"), Line("1.0", "2.0", "se chahar")),
            unpackLines(saidOnly(packLines(told))))
    }

    @Test fun aLineWithNoShareIsFoldedIntoItsNeighbour() {
        val lines = listOf(Line("0", "1", "aaaaa"), Line("1", "2", "bbbbb"), Line("2", "3", "ccccc"))
        assertEquals(listOf(Line("0", "3", "aaaaa bbbbb ccccc\nhi")), retell(lines, "hi"))
        assertSame(lines, retell(lines, ""))
    }
}
