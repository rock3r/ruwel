package oracle

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** #472: a scenario that never gets idle stops the run with a message, instead of running for hours. */
class ScenarioTimeoutTest {
    @Test
    fun `a scenario that runs too long is stopped and named`() {
        val messages = mutableListOf<String>()
        var at = "step 1 (down)"
        withScenarioTimeout("split_layouts, scenario drag", seconds = 1, step = { at }, onTimeout = { synchronized(messages) { messages += it } }) {
            at = "step 6 (move)"
            Thread.sleep(2_500)
        }
        assertEquals(1, messages.size, "$messages")
        assertTrue("split_layouts, scenario drag did not finish in 1 s; it was at step 6 (move)" in messages[0], messages[0])
    }

    @Test
    fun `a scenario that finishes in time is not stopped`() {
        val messages = mutableListOf<String>()
        val result = withScenarioTimeout("buttons, scenario click", seconds = 5, step = { "?" }, onTimeout = { messages += it }) { 42 }
        assertEquals(42, result)
        Thread.sleep(100)
        assertEquals(emptyList(), messages)
    }

    @Test
    fun `the default timeout leaves room for a slow scenario`() {
        // split_buttons' held_keys takes longer than 300 s on the test Mac in a desktop session.
        assertEquals(900L, DEFAULT_SCENARIO_TIMEOUT_S)
    }
}
