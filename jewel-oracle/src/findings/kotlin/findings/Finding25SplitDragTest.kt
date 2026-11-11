// Finding: a split layout without pane minimums cannot be dragged. SplitLayoutImpl's drag adds the
// two minimums in pixels, and Dp.Unspecified.toPx() is NaN, so `NaN <= size` is false and every
// drag delta is dropped.
package findings

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.HorizontalSplitLayout
import org.jetbrains.jewel.ui.component.SplitLayoutState

class Finding25SplitDragTest {
    /** Drags the divider of a 400 dp wide split 60 dp right and returns the divider position after. */
    @OptIn(ExperimentalTestApi::class)
    private fun dragged(firstMin: Dp, secondMin: Dp): Float {
        val state = SplitLayoutState(0.5f)
        runComposeUiTest {
            setContent {
                IntUiTheme(isDark = false) {
                    Box(Modifier.size(400.dp, 100.dp)) {
                        HorizontalSplitLayout(
                            first = { Box(Modifier.fillMaxSize()) },
                            second = { Box(Modifier.fillMaxSize()) },
                            modifier = Modifier.fillMaxSize(),
                            firstPaneMinWidth = firstMin,
                            secondPaneMinWidth = secondMin,
                            state = state,
                        )
                    }
                }
            }
            waitForIdle()
            // At density 1 the divider sits at 199.5 dp of the 399 dp the panes share.
            onRoot().performMouseInput {
                moveTo(Offset(200f, 50f)); press(); moveTo(Offset(260f, 50f)); release()
            }
            waitForIdle()
        }
        return state.dividerPosition
    }

    @Test
    fun aSplitWithoutMinimumsCannotBeDragged() = evidence("25-split-drag.txt", "Finding: a split layout without pane minimums cannot be dragged") {
        line("A 400 dp HorizontalSplitLayout at 0.5, its divider dragged 60 dp right with the mouse.")
        val unspecified = dragged(Dp.Unspecified, Dp.Unspecified)
        val zero = dragged(0.dp, 0.dp)
        line("Minimums Dp.Unspecified (the default): divider position after the drag $unspecified")
        line("Minimums 0.dp:                         divider position after the drag $zero")
        assertEquals(0.5f, unspecified, 0.002f)
        assertTrue(zero > 0.6f, "with 0.dp minimums the drag moves the divider")
        line()
        line("Result: with the default minimums the divider stays where it was; with 0.dp it follows the pointer.")
        line("SplitLayoutImpl's draggableState checks minFirstPositionPx + minSecondPositionPx <= size, and")
        line("Dp.Unspecified.toPx() is NaN, so the check is false and the delta is dropped.")
    }
}
