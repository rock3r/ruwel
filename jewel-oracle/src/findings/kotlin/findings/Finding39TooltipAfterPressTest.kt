// Finding: a tooltip that a press hid comes back over a pointer that rests (Jewel 0.43 on Compose
// 1.13). After a layout change Compose repeats the resting pointer's position as a Move, and
// JewelTooltipArea (TooltipArea.kt) starts its wait on every Move with no button held, without
// checking that the position changed.
@file:OptIn(androidx.compose.ui.InternalComposeUiApi::class, androidx.compose.ui.test.ExperimentalTestApi::class,
    androidx.compose.foundation.ExperimentalFoundationApi::class)

package findings

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.pointer.PointerButton
import androidx.compose.ui.input.pointer.PointerButtons
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import kotlin.test.Test
import kotlin.test.assertEquals
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.TextField
import org.jetbrains.jewel.ui.component.Tooltip

class Finding39TooltipAfterPressTest {
    /** Whether the tooltip shows, and the events its area got, after the [release] and after a [layoutChange] elsewhere. */
    private class Seen(val release: Boolean, val releaseEvents: List<String>, val layoutChange: Boolean, val layoutEvents: List<String>)

    @Suppress("DEPRECATION")
    private fun clickAndRest(content: @Composable () -> Unit): Seen {
        lateinit var seen: Seen
        runSkikoComposeUiTest(size = Size(480f, 240f), density = Density(2f)) {
            val events = mutableListOf<String>()
            val sibling = mutableStateOf(10.dp)
            setContent {
                IntUiTheme(isDark = false) {
                    Column(Modifier.padding(16.dp)) {
                        Box(Modifier.pointerInput(Unit) {
                            awaitPointerEventScope {
                                while (true) {
                                    val e = awaitPointerEvent(PointerEventPass.Initial)
                                    events += e.changes.first().position.let { "${e.type} at (${it.x}, ${it.y})" }
                                }
                            }
                        }) { Tooltip(tooltip = { Text("tip") }) { content() } }
                        Box(Modifier.size(20.dp, sibling.value))
                    }
                }
            }
            waitForIdle()
            mainClock.autoAdvance = false
            fun send(type: PointerEventType, pressed: Boolean) {
                scene.sendPointerEvent(type, Offset(80f, 60f), buttons = PointerButtons(isPrimaryPressed = pressed),
                    button = if (type == PointerEventType.Move) null else PointerButton.Primary)
            }
            // The tooltip's delay is 500 ms.
            fun shownAfterTheDelay(): Boolean {
                mainClock.advanceTimeBy(700)
                return onAllNodesWithText("tip").fetchSemanticsNodes().isNotEmpty()
            }
            fun click() {
                send(PointerEventType.Press, true)
                assertEquals(false, shownAfterTheDelay(), "a press hides the tooltip")
                events.clear()
                send(PointerEventType.Release, false)
            }
            send(PointerEventType.Move, false)
            assertEquals(true, shownAfterTheDelay(), "the pointer over the area shows the tooltip")
            click()
            val release = shownAfterTheDelay()
            val releaseEvents = events.toList()
            // The second click finds the focus already where it puts it, so its release changes no layout.
            click()
            assertEquals(false, shownAfterTheDelay(), "the second release shows nothing")
            events.clear()
            sibling.value = 16.dp
            seen = Seen(release, releaseEvents, shownAfterTheDelay(), events.toList())
        }
        return seen
    }

    @Test
    fun aTooltipComesBackOverARestingPointer() = evidence("39-tooltip-after-press.txt",
        "Finding: a tooltip that a press hid comes back over a pointer that rests") {
        line("Content in a Tooltip at density 2. The pointer moves onto it once, to one position, and never")
        line("moves again. A click hides the tooltip. \"Shown\" is read 700 ms later (the delay is 500 ms).")
        val field = clickAndRest { TextField(remember { TextFieldState("") }, Modifier.width(120.dp)) }
        val label = clickAndRest { Text("A label that is long enough") }
        for ((name, s) in listOf("Empty TextField" to field, "Text" to label)) {
            line()
            line("$name:")
            line("  after the release: shown=${s.release}, events ${s.releaseEvents}")
            line("  after a sibling below the area grows by 6 dp: shown=${s.layoutChange}, events ${s.layoutEvents}")
        }
        assertEquals(true, field.release, "the release that focuses the empty field brings the tooltip back")
        assertEquals(false, label.release, "a release that changes no layout brings nothing back")
        assertEquals(listOf("Release at (48.0, 28.0)"), label.releaseEvents)
        assertEquals(true, field.layoutChange && label.layoutChange, "a layout change elsewhere brings it back")
        assertEquals(setOf("Move at (48.0, 28.0)"), (field.layoutEvents + label.layoutEvents).toSet(),
            "the area gets only Moves, all at the position where the pointer rests")
        line()
        line("Result: Compose sends a Move at the unchanged position after a layout change, and the tooltip")
        line("area takes it for a pointer that moved. Reproduced.")
    }
}
