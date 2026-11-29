// Finding: focusing a selectable list with Tab sets its anchor but selects nothing, so the first key
// after a Tab does not behave as in a Swing JList. For each key from a fresh start, this test prints the
// selected rows and the lead row (state.lastActiveItemIndex). It gives focus as Tab does: the focus
// manager moves focus into the list, then an AWT KEY_TYPED '\t' event reaches it (the event that sets
// the anchor). It also runs without the KEY_TYPED event, as a control. Nothing here takes OS focus.
// The Swing side is docs/jewel-findings/38-first-key-swing.java.
@file:OptIn(ExperimentalTestApi::class, androidx.compose.ui.InternalComposeUiApi::class)

package findings

import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.test.withKeyDown
import androidx.compose.ui.unit.dp
import kotlin.test.Test
import org.jetbrains.jewel.foundation.lazy.SelectableLazyColumn
import org.jetbrains.jewel.foundation.lazy.SelectableLazyListState
import org.jetbrains.jewel.foundation.lazy.SelectionMode
import org.jetbrains.jewel.foundation.lazy.rememberSelectableLazyListState
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Text

class Finding17FirstKeyTest {
    private val cases: List<Pair<String, Pair<Key, Boolean>>> = listOf(
        "Down" to (Key.DirectionDown to false),
        "Up" to (Key.DirectionUp to false),
        "Shift+Down" to (Key.DirectionDown to true),
        "Shift+Up" to (Key.DirectionUp to true),
        "Home" to (Key.MoveHome to false),
        "End" to (Key.MoveEnd to false),
        "Space" to (Key.Spacebar to false),
    )

    /** Result of one fresh run: selected rows and lead row after focusing, then after [key]. */
    private fun run(mode: SelectionMode, key: Key?, shift: Boolean, typedTab: Boolean): Pair<String, String> {
        var afterFocus = ""
        var afterKey = ""
        runSkikoComposeUiTest(size = androidx.compose.ui.geometry.Size(300f, 500f)) {
            lateinit var state: SelectableLazyListState
            val before = FocusRequester()
            lateinit var focusManager: androidx.compose.ui.focus.FocusManager
            setContent {
                IntUiTheme(isDark = false) {
                    focusManager = LocalFocusManager.current
                    state = rememberSelectableLazyListState(selectionMode = mode)
                    Column {
                        Text("before", Modifier.size(20.dp).focusRequester(before).focusable())
                        SelectableLazyColumn(
                            Modifier.height(300.dp).testTag("list"),
                            selectionMode = mode,
                            state = state,
                        ) {
                            items(10, key = { it }) { Text("Row $it", Modifier.height(20.dp)) }
                        }
                    }
                }
            }
            waitForIdle()
            runOnIdle { before.requestFocus() }
            waitForIdle()
            // Tab's KEY_PRESSED moves focus; its KEY_TYPED '\t' reaches the list before the list's
            // LaunchedEffect(isFocused) runs, so both happen in one step, with no idle in between.
            val typed = KeyEvent(Key.Unknown, KeyEventType.Unknown, codePoint = '\t'.code)
            runOnIdle {
                focusManager.moveFocus(FocusDirection.Next)
                if (typedTab) scene.sendKeyEvent(typed)
            }
            waitForIdle()
            fun snap() = state.selectedKeys.map { it as Int }.sorted().toString() + " lead=" + state.lastActiveItemIndex
            afterFocus = snap()
            if (key != null) {
                onNodeWithTag("list").performKeyInput {
                    if (shift) withKeyDown(Key.ShiftLeft) { pressKey(key) } else pressKey(key)
                }
                waitForIdle()
                afterKey = snap()
            }
        }
        return afterFocus to afterKey
    }

    @Test
    fun theFirstKeyAfterTabDiffersFromSwing() = evidence("38-first-key.txt", "Finding: the first key after Tab focus in a SelectableLazyColumn") {
        val tab = mutableMapOf<String, String>()
        for (typed in listOf(true, false)) {
            line("== focus via ${if (typed) "focus move + KEY_TYPED Tab (real Tab)" else "focus move only"} ==")
            for (mode in listOf(SelectionMode.Multiple, SelectionMode.Single)) {
                line("-- $mode: after focus = ${run(mode, null, false, typed).first}")
                for ((name, kb) in cases) {
                    val (_, after) = run(mode, kb.first, kb.second, typed)
                    line("$mode | $name | $after")
                    if (typed) tab["$mode $name"] = after
                }
            }
        }
        // The finding holds while the first Down after a Tab selects row 1 and Up selects nothing.
        // A Swing JList selects row 0 and row 9 (38-first-key-swing.txt).
        kotlin.test.assertEquals("[1] lead=1", tab["Multiple Down"])
        kotlin.test.assertEquals("[] lead=0", tab["Multiple Up"])
        kotlin.test.assertEquals("[1] lead=1", tab["Single Down"])
        kotlin.test.assertEquals("[] lead=0", tab["Single Up"])
    }
}
