@file:OptIn(ExperimentalTestApi::class)

package fixtures

import androidx.compose.ui.test.*
import kotlin.test.Test
import oracle.runComposeTest

/**
 * The checkbox and radio fixtures keep their values in a singleton that outlives each oracle window.
 * The on-screen oracle composes a new window per capture without calling reset(), after the
 * scenarios that click the controls, so each new composition must start from the initial values.
 */
class SelectionFixturesTest {
    @Test
    fun aNewCheckboxesWindowStartsUncheckedAfterAScenarioCheckedIt() {
        runComposeTest(CheckboxesFixture) {
            setContent { CheckboxesFixture.Content() }
            onNodeWithTag("cb_off").performClick()
            onNodeWithTag("dark_cb_on").performClick()
            waitForIdle()
            onNodeWithTag("cb_off").assertIsOn()
            onNodeWithTag("dark_cb_on").assertIsOff()
        }
        // No reset() here, as in the on-screen oracle.
        runComposeTest(CheckboxesFixture) {
            setContent { CheckboxesFixture.Content() }
            waitForIdle()
            onNodeWithTag("cb_off").assertIsOff()
            onNodeWithTag("dark_cb_on").assertIsOn()
        }
    }

    @Test
    fun aNewRadiosWindowStartsOnOptionBAfterAScenarioSelectedA() {
        runComposeTest(RadiosFixture) {
            setContent { RadiosFixture.Content() }
            onNodeWithTag("r_a").performClick()
            waitForIdle()
            onNodeWithTag("r_a").assertIsSelected()
        }
        runComposeTest(RadiosFixture) {
            setContent { RadiosFixture.Content() }
            waitForIdle()
            onNodeWithTag("r_a").assertIsNotSelected()
            onNodeWithTag("r_b").assertIsSelected()
        }
    }
}
