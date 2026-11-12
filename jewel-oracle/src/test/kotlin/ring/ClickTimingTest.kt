package ring

import kotlinx.coroutines.runBlocking
import oracle.CLICK_GAP_MS
import oracle.DOUBLE_CLICK_GAP_MS
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The on-screen oracle's clicks on a fake clock: each event with its time and AWT click count. */
class ClickTimingTest {
    private var clock = 0L
    private val events = mutableListOf<Triple<String, Long, Int>>()
    private val mouse = object : PrimaryMouse {
        override suspend fun down(px: Int, py: Int, count: Int) { events += Triple("down", clock, count) }
        override suspend fun up(px: Int, py: Int, count: Int) { events += Triple("up", clock, count) }
    }
    private val timing = ClickTiming({ clock }, { clock += it })

    /** Runs a step as the oracle's loop does, then its 500 ms pause. */
    private fun step(block: suspend () -> Unit) = runBlocking { block(); clock += 500 }
    private fun click() = step { timing.spaced { mouse.down(0, 0); mouse.up(0, 0) } }
    private fun doubleClick() = step { timing.spaced { timing.doubleClick(mouse, 0, 0) } }

    /** Fails if the on-screen oracle leaves two click steps within Jewel's 500 ms double-click delay. */
    @Test
    fun twoClickStepsStartMoreThanTheDoubleClickDelayApart() {
        click(); click()
        val downs = events.filter { it.first == "down" }
        assertEquals(listOf(1, 1), downs.map { it.third }, "two single clicks")
        assertTrue(downs[1].second - downs[0].second >= CLICK_GAP_MS, "${downs[1].second - downs[0].second} ms apart")
        assertTrue(CLICK_GAP_MS > 500)
    }

    @Test
    fun aDoubleClickIsTwoClicksCountedOneAndTwo() {
        doubleClick()
        assertEquals(
            listOf(Triple("down", 0L, 1), Triple("up", 0L, 1), Triple("down", DOUBLE_CLICK_GAP_MS, 2), Triple("up", DOUBLE_CLICK_GAP_MS, 2)),
            events,
        )
    }

    @Test
    fun aClickAfterADoubleClickWaitsFromItsSecondClick() {
        doubleClick(); click()
        assertEquals(DOUBLE_CLICK_GAP_MS + CLICK_GAP_MS, events.last { it.first == "down" }.second)
    }

    @Test
    fun aClickLongAfterTheLastOneDoesNotWait() {
        click(); clock += 2000; click()
        assertEquals(2500L, events.last { it.first == "down" }.second)
    }
}
