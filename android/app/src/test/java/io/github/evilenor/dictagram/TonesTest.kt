package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class TonesTest {
    private val hand = String(Character.toChars(0x1F44D))
    private val victory = String(Character.toChars(0x270C))
    private val face = String(Character.toChars(0x1F600))
    private fun tone(n: Int) = String(Character.toChars(0x1F3FA + n))
    // a person at a computer is three signs joined, and the tone belongs after the first of them
    private val coder = "\uD83E\uDDD1\u200D\uD83D\uDCBB"
    private val player = "\u26F9\uFE0F\u200D\u2642\uFE0F"

    @Before
    fun learn() = Tones.learn(listOf(hand, "$victory\uFE0F", coder, player))

    @Test
    fun whatIsSeveralSignsTakesItsToneAfterTheFirst() {
        assertEquals("\uD83E\uDDD1" + tone(3) + "\u200D\uD83D\uDCBB", Tones.of(coder, 3))
        assertEquals(coder, Tones.base(Tones.of(coder, 3)))
        // what asked for colour right after the first sign is replaced by the tone, the later one stays
        assertEquals("\u26F9" + tone(2) + "\u200D\u2642\uFE0F", Tones.of(player, 2))
        assertEquals(player, Tones.base(Tones.of(player, 2)))
    }

    @Test
    fun aHandTakesEachToneAndGivesItBack() {
        for (n in 1..5) {
            assertEquals(hand + tone(n), Tones.of(hand, n))
            assertEquals(hand, Tones.base(hand + tone(n)))
            assertEquals(victory + tone(n), Tones.of(victory, n))
            // unless it asks to be an emoji, a plain victory hand is drawn as a black and white sign
            assertEquals(victory + "\uFE0F", Tones.base(victory + tone(n)))
            assertEquals(victory + tone(n), Tones.of(victory + "\uFE0F", n))
            assertEquals(victory + "\uFE0F", Tones.of(victory + tone(n), 0))
        }
    }

    @Test
    fun aTonedOneCanChangeItsToneOrLoseIt() {
        assertEquals(hand + tone(5), Tones.of(hand + tone(1), 5))
        assertEquals(hand, Tones.of(hand + tone(3), 0))
        assertTrue(Tones.takes(hand + tone(2)))
    }

    @Test
    fun whatIsNotAHandOrAPersonStaysAsItIs() {
        assertFalse(Tones.takes(face))
        assertEquals(face, Tones.of(face, 3))
        // a tone on its own is not stripped to nothing
        assertEquals(tone(1), Tones.base(tone(1)))
    }
}