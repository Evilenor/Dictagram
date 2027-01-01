package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class FloatingTest {
    @Test
    fun narrowerThanThePhoneAndNeverWiderThanAHand() {
        // a 360 dp wide phone at 2 px per dp: 84 of every 100 px
        assertEquals(605, Floating.wide(720, 1560, 2f))
        // a tablet: 360 dp at most
        assertEquals(720, Floating.wide(1600, 2560, 2f))
        // a phone on its side: 420 dp at most, well under the width
        assertEquals(840, Floating.wide(1560, 720, 2f))
        assertTrue(Floating.wide(960, 540, 1.5f) < 960)
    }

    @Test
    fun staysInsideTheRoomThereIs() {
        assertEquals(50, Floating.held(20, 50, 400))
        assertEquals(400, Floating.held(900, 50, 400))
        assertEquals(120, Floating.held(120, 50, 400))
        // taller than the screen: it stands on the floor
        assertEquals(50, Floating.held(120, 50, -30))
    }
}
