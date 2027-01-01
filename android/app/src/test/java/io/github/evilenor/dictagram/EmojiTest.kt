package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class EmojiTest {
    private val grin = "\uD83D\uDE00"
    private val heart = "\u2764\uFE0F"
    private val dog = "\uD83D\uDC15"
    private val puppy = "\uD83D\uDC36"
    private val iran = "\uD83C\uDDEE\uD83C\uDDF7"

    private val english = Emojis.parse("en",
        "$grin\tgrinning face|face|grin\n$heart\tred heart|heart|love|you\n$puppy\tdog face|dog|face|pet\n" +
            "$dog\tdog|pet\n$iran\tflag: Iran|flag\n")

    @Test
    fun theExactNameComesBeforeAnExactSearchWord() {
        assertEquals(listOf(dog, puppy), Emojis.search(english, "dog"))
    }

    @Test
    fun everyTypedWordMustBeginAWordOfTheEmoji() {
        assertEquals(listOf(puppy), Emojis.search(english, "dog fa"))
        assertEquals(listOf(iran), Emojis.search(english, "ir"))
        assertEquals(emptyList<String>(), Emojis.search(english, "dog heart"))
        assertEquals(emptyList<String>(), Emojis.search(english, "  "))
    }

    @Test
    fun aWordNamesItsEmoji() {
        assertEquals(dog, Emojis.meant(english, "dog"))
        assertEquals(heart, Emojis.meant(english, "love"))
    }

    @Test
    fun shortAndLooseWordsNameNothing() {
        assertNull(Emojis.meant(english, "do"))
        assertNull(Emojis.meant(english, "you"))
        assertNull(Emojis.meant(english, "pizza"))
        assertNull(Emojis.meant(english, ""))
    }

    @Test
    fun persianIsFoundWithAndWithoutTheHalfSpace() {
        // "lady beetle", written with a half space between its two parts
        val persian = Emojis.parse("fa", "X\t\u06A9\u0641\u0634\u200C\u062F\u0648\u0632\u06A9\n")
        assertEquals("X", Emojis.meant(persian, "\u06A9\u0641\u0634\u062F\u0648\u0632\u06A9"))
        assertEquals(listOf("X"), Emojis.search(persian, "\u06A9\u0641\u0634\u200C\u062F"))
    }

    @Test
    fun turkishCapitalsAreLoweredAsTurkishDoes() {
        // "Irlanda" with the dotted capital I of Turkish
        val turkish = Emojis.parse("tr", "X\t\u0130rlanda\n")
        assertEquals("X", Emojis.meant(turkish, "irlanda"))
    }
}
