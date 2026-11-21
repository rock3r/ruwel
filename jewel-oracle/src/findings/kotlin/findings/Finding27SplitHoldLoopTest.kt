// Finding: a split layout never gets idle while its divider is held at a pane minimum (Jewel 0.43
// on Compose 1.13). SplitLayoutImpl writes state.dividerPosition in two places with two formulas:
// the drag callback (size * position + offset, clamped, divided by size) and the measure pass
// (adjustedFirstSize / availableSpace). At some positions the two differ in the last bit of the
// Float. Each measure changes the layout, so Compose sends a synthetic move to the held pointer, the
// draggable passes it on as a drag of zero, the drag callback writes its value, the next measure
// writes the other one, and so on, every frame.
@file:OptIn(androidx.compose.ui.InternalComposeUiApi::class, androidx.compose.ui.test.ExperimentalTestApi::class)

package findings

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.pointer.PointerButton
import androidx.compose.ui.input.pointer.PointerButtons
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import kotlin.test.Test
import kotlin.test.assertTrue
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.HorizontalSplitLayout
import org.jetbrains.jewel.ui.component.SplitLayoutState

class Finding27SplitHoldLoopTest {
    @Suppress("DEPRECATION")
    @Test
    fun aDividerHeldAtTheFirstMinimumNeverGetsIdle() = evidence("27-split-hold-loop.txt",
        "Finding: a split layout never gets idle while its divider is held at a pane minimum") {
        line("A 416 x 100 dp HorizontalSplitLayout at density 2, 12 dp from the window's left edge (the")
        line("split_layouts fixture's light split), minimums 80 and 120 dp, at 0.5. The mouse presses the divider,")
        line("moves far left and holds there. The events go to the Compose scene directly, and the test clock")
        line("does not advance by itself: the test steps it one frame at a time and counts the writes to")
        line("state.dividerPosition. (A node query or waitForIdle would wait for an idle that never comes.)")
        val state = SplitLayoutState(0.5f)
        var held = emptyList<Float>()
        var released = -1
        runSkikoComposeUiTest(size = Size(880f, 300f), density = Density(2f)) {
            setContent {
                IntUiTheme(isDark = false) {
                    Box(Modifier.padding(12.dp).size(416.dp, 100.dp)) {
                        HorizontalSplitLayout(
                            first = { Box(Modifier.fillMaxSize()) },
                            second = { Box(Modifier.fillMaxSize()) },
                            modifier = Modifier.fillMaxSize(),
                            firstPaneMinWidth = 80.dp,
                            secondPaneMinWidth = 120.dp,
                            state = state,
                        )
                    }
                }
            }
            waitForIdle()
            mainClock.autoAdvance = false
            val values = mutableListOf<Float>()
            val observer = Snapshot.registerGlobalWriteObserver { synchronized(values) { values += state.dividerPosition } }
            try {
                // In window pixels: the divider is at 24 + 415, the scenario's [219, 60] in points.
                fun send(type: PointerEventType, x: Float, pressed: Boolean) {
                    scene.sendPointerEvent(type, Offset(x, 120f), buttons = PointerButtons(isPrimaryPressed = pressed),
                        button = if (type == PointerEventType.Move) null else PointerButton.Primary)
                    mainClock.advanceTimeByFrame()
                }
                send(PointerEventType.Move, 438f, false)
                send(PointerEventType.Press, 438f, true)
                send(PointerEventType.Move, 40f, true)
                val before = synchronized(values) { values.size }
                repeat(FRAMES) { mainClock.advanceTimeByFrame() }
                held = synchronized(values) { values.drop(before) }
                send(PointerEventType.Release, 40f, false)
                val afterRelease = synchronized(values) { values.size }
                repeat(FRAMES) { mainClock.advanceTimeByFrame() }
                released = synchronized(values) { values.size } - afterRelease
            } finally {
                observer.dispose()
            }
        }
        line()
        line("Held at the first minimum for $FRAMES frames: ${held.size} writes to the divider position,")
        line("distinct values ${held.distinct().sorted()}.")
        line("After the release, over $FRAMES more frames: $released writes.")
        assertTrue(held.size >= FRAMES, "the divider position keeps changing while held: ${held.size} writes in $FRAMES frames")
        assertTrue(held.distinct().size >= 2, "two values take turns: ${held.distinct()}")
        assertTrue(released == 0, "the writes stop with the release")
        line()
        line("Result: while the divider is held, every frame writes the divider position again, with two values")
        line("one Float step apart, so Compose never gets idle; the release stops it. Reproduced. The same")
        line("scenario settles with Jewel 0.42 on Compose 1.12.1 and hangs with Jewel 0.42 on Compose")
        line("1.13.0-beta01, so Compose 1.13 starts the loop, and Jewel's two formulas keep it going.")
    }

    private companion object {
        const val FRAMES = 30
    }
}
