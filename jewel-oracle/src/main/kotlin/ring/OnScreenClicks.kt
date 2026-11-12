// The on-screen oracle's click timing (#212), apart from AWT so ClickTimingTest can run it on a
// fake clock: a click step starts CLICK_GAP_MS after the last click at the earliest, and a
// double_click step sends two primary clicks DOUBLE_CLICK_GAP_MS apart, the second with AWT's
// click count 2. oracle/ClickSpacing.kt has the numbers and the headless side.
package ring

import oracle.ClickSpacing
import oracle.DOUBLE_CLICK_GAP_MS

/** The primary button of the oracle's synthetic mouse; [count] is AWT's click count. */
internal interface PrimaryMouse {
    suspend fun down(px: Int, py: Int, count: Int = 1)
    suspend fun up(px: Int, py: Int, count: Int = 1)
}

/** Spaces the clicks of a scenario on [now], in milliseconds, waiting with [sleep]. */
internal class ClickTiming(private val now: () -> Long, private val sleep: suspend (Long) -> Unit) {
    private val spacing = ClickSpacing()

    /** Runs [click] once the gap after the last click has passed, and notes when it ended. */
    suspend fun spaced(click: suspend () -> Unit) {
        spacing.wait(now()).takeIf { it > 0 }?.let { sleep(it) }
        click()
        spacing.clicked(now())
    }

    /** Two primary clicks at one point, [DOUBLE_CLICK_GAP_MS] apart. */
    suspend fun doubleClick(mouse: PrimaryMouse, px: Int, py: Int) {
        mouse.down(px, py); mouse.up(px, py)
        sleep(DOUBLE_CLICK_GAP_MS)
        mouse.down(px, py, 2); mouse.up(px, py, 2)
    }
}
