// Finding: Tab goes round the window's controls while a Got It tooltip shows, and never gets to the
// tooltip's link and buttons, as its popup isn't focusable.
@file:OptIn(ExperimentalTestApi::class)

package findings

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SkikoComposeUiTest
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.click
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.dp
import kotlin.test.Test
import kotlin.test.assertEquals
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.gotit.GotItButton
import org.jetbrains.jewel.ui.component.gotit.GotItButtons
import org.jetbrains.jewel.ui.component.gotit.GotItLink
import org.jetbrains.jewel.ui.component.gotit.GotItTooltip

class GotItFindingsTest {
    @Composable
    private fun Control(name: String, onClick: () -> Unit = {}) = OutlinedButton(onClick, Modifier.testTag(name)) { Text(name) }

    /** The text of what has the focus. */
    private fun SkikoComposeUiTest.focused() =
        onAllNodes(SemanticsMatcher.expectValue(SemanticsProperties.Focused, true)).fetchSemanticsNodes()
            .map { node -> node.config.getOrNull(SemanticsProperties.Text)?.joinToString() }

    @Test
    fun tabDoesNotGetToTheTooltip() = evidence("60-got-it-tab.txt", "Finding: the keyboard doesn't get to the controls of a Got It tooltip") {
        line("A window with the buttons Before, Anchor and After. A click on Anchor shows its Got It tooltip, with the link More and the")
        line("buttons Got it and Skip. Then Tab, six times: there are six controls.")
        var shown by mutableStateOf(false)
        runSkikoComposeUiTest(size = Size(500f, 400f)) {
            setContent {
                IntUiTheme(isDark = false) {
                    Column(Modifier.padding(16.dp)) {
                        Control("Before")
                        GotItTooltip("A tip", shown, { shown = false }, link = GotItLink.Regular("More") {},
                            buttons = GotItButtons(primary = GotItButton("Got it") {}, secondary = GotItButton("Skip") {})) { Control("Anchor") { shown = true } }
                        Control("After")
                    }
                }
            }
            onNodeWithTag("Anchor").performMouseInput { click() }
            waitForIdle()
            onNodeWithText("Got it").assertIsDisplayed()
            val steps = List(6) {
                onAllNodes(isRoot())[0].performKeyInput { pressKey(Key.Tab) }
                waitForIdle()
                focused().joinToString()
            }
            line("The focus after each Tab: ${steps.joinToString(" > ")}")
            assertEquals(listOf("After", "Before", "Anchor", "After", "Before", "Anchor"), steps)
        }
        line()
        line("Result: the focus goes round the window's three buttons. It never gets to More, Got it or Skip.")
    }
}
