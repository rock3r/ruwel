// Finding: a selectable list's key actions can index past the end after its rows change. The list
// keeps its keyboard anchor (lastActiveItemIndex) when the app removes rows and clears the selection,
// and Shift+Up then reads keys[anchor - 1] in the shorter list. The test drives a real
// SelectableLazyColumn with a click and key presses.
@file:OptIn(ExperimentalTestApi::class)

package findings

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SkikoComposeUiTest
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.test.withKeyDown
import androidx.compose.ui.unit.dp
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.jetbrains.jewel.foundation.lazy.SelectableLazyListState
import org.jetbrains.jewel.foundation.lazy.rememberSelectableLazyListState
import org.jetbrains.jewel.foundation.lazy.SelectableLazyColumn
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Text

class Finding30ListAnchorTest {
    /**
     * A list of 20 rows: click the last one, shrink the list to 5 rows and clear the selection, as an
     * app does when it replaces the list's content, then press [key] (with Shift when [shift]).
     * Returns the anchor before the key and what the key threw, if anything.
     */
    private fun run(key: Key, shift: Boolean): Pair<Int?, Throwable?> {
        var anchor: Int? = null
        var thrown: Throwable? = null
        try {
            runSkikoComposeUiTest(size = androidx.compose.ui.geometry.Size(200f, 500f)) {
                var count by mutableIntStateOf(20)
                lateinit var state: SelectableLazyListState
                setContent {
                    IntUiTheme(isDark = false) {
                        state = rememberSelectableLazyListState()
                        SelectableLazyColumn(Modifier.fillMaxSize().testTag("list"), state = state) {
                            items(count, key = { it }) { Text("Row $it", Modifier.height(20.dp)) }
                        }
                    }
                }
                waitForIdle()
                onNodeWithText("Row 19").performClick()
                waitForIdle()
                assertEquals(setOf<Any>(19), state.selectedKeys, "the click selects row 19")
                count = 5
                state.selectedKeys = emptySet()
                waitForIdle()
                anchor = state.lastActiveItemIndex
                try {
                    onNodeWithTag("list").performKeyInput { if (shift) withKeyDown(Key.ShiftLeft) { pressKey(key) } else pressKey(key) }
                    waitForIdle()
                } catch (t: Throwable) {
                    thrown = t
                }
            }
        } catch (t: Throwable) {
            if (thrown == null) thrown = t
        }
        return anchor to thrown
    }

    private fun Throwable.root(): Throwable = generateSequence(this) { it.cause }.last()

    @Test
    fun shiftUpIndexesPastTheEndAfterTheRowsShrink() = evidence("30-list-anchor.txt", "Finding: a selectable list's key actions can index past the end after its rows change") {
        line("SelectableLazyColumn of 20 rows in IntUiTheme. Click Row 19, then set the rows to 5 and clear state.selectedKeys.")
        val (upAnchor, upThrown) = run(Key.DirectionUp, shift = false)
        line("Control, Up: anchor before the key = $upAnchor, thrown = ${upThrown?.root() ?: "nothing"}")
        val (anchor, thrown) = run(Key.DirectionUp, shift = true)
        line("Shift+Up:    anchor before the key = $anchor, thrown = ${thrown?.root() ?: "nothing"}")
        thrown?.root()?.stackTrace?.firstOrNull { it.className.contains("jewel") }?.let { line("  thrown at $it") }
        assertEquals(19, anchor, "the anchor stays at row 19 in a list of 5 rows")
        assertNull(upThrown, "plain Up uses getOrNull and does not throw")
        assertTrue(thrown?.root() is IndexOutOfBoundsException, "Shift+Up throws IndexOutOfBoundsException")
        line()
        line("Result: the anchor outlives the shorter list, and Shift+Up reads keys[18] in a list of 5 keys and throws.")
    }
}
