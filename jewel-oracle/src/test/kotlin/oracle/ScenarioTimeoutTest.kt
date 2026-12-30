package oracle

import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicReference
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * [withScenarioTimeout] waits for its watchdog before it returns, so nothing can call `onTimeout`
 * after that.
 */
class ScenarioTimeoutTest {
    @Test
    fun `work at the limit is reported once, with the step where it is then`() {
        val at = AtomicReference("step 5 (down)")
        val messages = CopyOnWriteArrayList<String>()
        val reported = CountDownLatch(1)
        val result = withScenarioTimeout("split_layouts, scenario drag", seconds = 1, step = { at.get() },
            onTimeout = { messages += it; reported.countDown() }) {
            at.set("step 6 (move)")
            // Work that hangs until the watchdog finds it. The limit is only for a watchdog that never does.
            assertTrue(reported.await(60, TimeUnit.SECONDS), "nobody stopped the scenario")
            at.set("step 7 (up)")
            "done"
        }
        assertEquals("done", result)
        assertEquals(1, messages.size, "$messages")
        assertTrue("split_layouts, scenario drag did not finish in 1 s; it was at step 6 (move)." in messages.single(), messages.single())
    }

    @Test
    fun `work that ends before the limit gives its result and is never reported`() {
        val messages = CopyOnWriteArrayList<String>()
        // A busy computer can stand still for a second, but not for a minute.
        val result = withScenarioTimeout("split_layouts, scenario drag", seconds = 60, step = { "step 6 (move)" }, onTimeout = { messages += it }) { 42 }
        assertEquals(42, result)
        assertEquals(emptyList(), messages.toList())
    }

    /** The `held_keys` scenario of `split_buttons` takes longer than 300 s on a slow desktop. */
    @Test
    fun `the default limit is 900 seconds`() {
        assertEquals(900, DEFAULT_SCENARIO_TIMEOUT_S)
        if (System.getProperty("oracle.scenarioTimeout") == null) assertEquals(DEFAULT_SCENARIO_TIMEOUT_S, SCENARIO_TIMEOUT_S)
    }
}
