package ring

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * Issue #97: the on-screen oracle takes no OS focus unless a run asks for real focus changes, and
 * it fails when it took the focus anyway.
 */
class FocusModeTest {
    @Test
    fun theDefaultTakesNoFocus() {
        assertEquals(FocusMode.NONE, FocusMode.of(null, null))
        assertEquals(FocusMode.NONE, FocusMode.of("none", ""))
        assertFalse(FocusMode.NONE.focusableWindows, "with no focus, the oracle windows cannot take the focus")
    }

    @Test
    fun realFocusIsExplicit() {
        assertEquals(FocusMode.REAL, FocusMode.of("real", null))
        assertTrue(FocusMode.REAL.focusableWindows)
        assertFailsWith<IllegalArgumentException> { FocusMode.of("yes", null) }
    }

    @Test
    fun interferenceNeedsRealFocus() {
        val e = assertFailsWith<IllegalArgumentException> { FocusMode.of(null, "true") }
        assertTrue("oracle.focus=real" in e.message!!, e.message)
        assertEquals(FocusMode.REAL, FocusMode.of("real", "true"))
    }

    @Test
    fun theGuardPassesWhileTheAppIsInactiveAndInTheBack() {
        val guard = NoFocusGuard { AppFocus(active = false, frontmost = false) }
        assertEquals(emptyList(), guard.violations())
        assertEquals(1, guard.checks)
    }

    @Test
    fun theGuardFailsWhenMacOsReportsTheAppActiveOrInFront() {
        assertEquals(listOf("macOS reports the oracle app as active", "the oracle app is the frontmost app"),
            NoFocusGuard { AppFocus(active = true, frontmost = true) }.violations())
    }

    @Test
    fun theGuardKeepsEveryWindowActivation() {
        var state = AppFocus(active = true, frontmost = false)
        val guard = NoFocusGuard { state }
        guard.record("the buttons window became the active window")
        // The app went to the back again before the check: the recorded activation still fails it.
        state = AppFocus(active = false, frontmost = false)
        assertEquals(listOf("the buttons window became the active window"), guard.violations())
    }

    @Test
    fun theGuardPassesWherePlatformCannotTell() {
        assertEquals(emptyList(), NoFocusGuard { null }.violations())
    }
}
