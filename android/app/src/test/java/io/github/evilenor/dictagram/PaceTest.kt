package io.github.evilenor.dictagram

import org.junit.Assert.assertEquals
import org.junit.Test

class PaceTest {
    /** the level and vote after dictations of 10 s that took [work] ms each, one after the other */
    private fun after(level: Int, vararg work: Long): Pair<Int, Int> =
        work.fold(level to 0) { (at, vote), ms -> Pace.next(at, vote, ms, 10_000) }

    @Test fun oneSlowDictationChangesNothing() {
        assertEquals(Pace.CAREFUL to 1, after(Pace.CAREFUL, 8_000))
        assertEquals(Pace.CAREFUL to 0, after(Pace.CAREFUL, 8_000, 4_000))
    }

    @Test fun twoSlowOnesMoveOneLevel() {
        assertEquals(Pace.QUICK to 0, after(Pace.CAREFUL, 8_000, 7_000))
        assertEquals(Pace.LIGHT to 0, after(Pace.QUICK, 7_000, 7_000))
    }

    @Test fun aPhoneFarTooSlowGoesStraightToTheLightest() {
        assertEquals(Pace.LIGHT to 0, after(Pace.CAREFUL, 13_000, 14_000))
    }

    @Test fun twoFastOnesMoveBack() {
        assertEquals(Pace.QUICK to 0, after(Pace.LIGHT, 2_000, 2_000))
        assertEquals(Pace.CAREFUL to 0, after(Pace.QUICK, 1_500, 2_000))
    }

    @Test fun theEndsAndTheMiddleStay() {
        assertEquals(Pace.LIGHT to 0, after(Pace.LIGHT, 9_000, 9_000))
        assertEquals(Pace.CAREFUL to 0, after(Pace.CAREFUL, 500, 500))
        // a mid-range phone settles instead of swinging
        assertEquals(Pace.LIGHT to 0, after(Pace.LIGHT, 4_400, 4_400))
    }

    @Test fun aShortDictationSaysNothing() {
        assertEquals(Pace.CAREFUL to 1, Pace.next(Pace.CAREFUL, 1, 9_000, 2_000))
    }
}
