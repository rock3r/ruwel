package ring

import fixtures.ControlState
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * A step can disable the control under the pointer (the disable fixture, #443). Jewel ends the
 * hover of a disabled control, so the state check must not ask for one.
 */
class DisabledStateCheckTest {
    private val target = Control(10f, 10f, 80f, 30f, disabled = false)
    private val pointer = 40 to 20

    @Test
    fun a_control_disabled_under_the_pointer_is_not_expected_hovered() {
        val actual = mapOf("dis_target" to ControlState().also { it.disabled = true })
        val expected = expectedState("key", pointer, false, mapOf("dis_target" to target), actual.keys, true, null,
            disabledNow = actual.filterValues { it.disabled }.keys)
        assertEquals(emptyList(), stateMismatches(expected, actual))
    }

    @Test
    fun an_enabled_control_under_the_pointer_is_still_expected_hovered() {
        val actual = mapOf("dis_target" to ControlState())
        val expected = expectedState("key", pointer, false, mapOf("dis_target" to target), actual.keys, true, null,
            disabledNow = actual.filterValues { it.disabled }.keys)
        assertTrue(stateMismatches(expected, actual).single().startsWith("dis_target should be hovered"))
    }
}
