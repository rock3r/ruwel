// Finding: a submenu closes when the pointer crosses another item on the way to it. Jewel's menu
// items deselect the open submenu as soon as one of them is hovered (Menu.kt, `LaunchedEffect(
// it.isHovered) { if (it.isHovered) deselectSubmenu() }`), with no check of where the pointer goes.
// The test opens a PopupMenu in-window, as Jewel draws popups by default, hovers its submenu item,
// and moves the pointer in a straight line toward the submenu's last item, over the parent's next item.
@file:OptIn(ExperimentalTestApi::class)

package findings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.test.SkikoComposeUiTest
import androidx.compose.ui.unit.dp
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.PopupMenu
import org.jetbrains.jewel.ui.component.Text

class Finding28SubmenuPathTest {
    private fun SkikoComposeUiTest.exists(text: String) = onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty()
    /** The bounds of [text] in the window, in px (= dp here: density 1). Menus are popups, so not in the main root. */
    private fun SkikoComposeUiTest.bounds(text: String) = onAllNodesWithText(text).onFirst().fetchSemanticsNode().boundsInWindow
    private fun SkikoComposeUiTest.moveTo(p: Offset) {
        onAllNodes(isRoot())[0].performMouseInput { moveTo(p) }
        waitForIdle()
    }

    @Test
    fun aSubmenuClosesWhenThePointerCrossesTheNextItem() = evidence("28-submenu-path.txt", "Finding: a submenu closes when the pointer crosses another item on the way to it") {
        line("PopupMenu in IntUiTheme (light), drawn in-window. Items: New (submenu: File, Folder, Template), Open, Close.")
        runSkikoComposeUiTest(size = androidx.compose.ui.geometry.Size(500f, 300f)) {
            setContent {
                IntUiTheme(isDark = false) {
                    Box(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(16.dp)) {
                        Box(Modifier.align(Alignment.TopStart)) {
                            PopupMenu(onDismissRequest = { true }, horizontalAlignment = Alignment.Start) {
                                submenu(submenu = {
                                    selectableItem(false, onClick = {}) { Text("File") }
                                    selectableItem(false, onClick = {}) { Text("Folder") }
                                    selectableItem(false, onClick = {}) { Text("Template") }
                                }) { Text("New") }
                                selectableItem(false, onClick = {}) { Text("Open") }
                                selectableItem(false, onClick = {}) { Text("Close") }
                            }
                        }
                    }
                }
            }
            waitForIdle()
            val new = bounds("New")
            moveTo(Offset(new.left + 10f, new.center.y))
            assertTrue(exists("Template"), "hovering New opens its submenu")
            val open = bounds("Open")
            val template = bounds("Template")
            line("Hovered New at x ${new.left + 10}, y ${new.center.y}: the submenu is open (Template at x ${template.left}..${template.right}, y ${template.top}..${template.bottom}).")
            line("Open, the parent's next item: y ${open.top}..${open.bottom}.")

            // A straight line from the pointer to the middle of Template, in 1 px steps along y.
            val from = Offset(new.left + 10f, new.center.y)
            val to = Offset(template.left + 20f, template.center.y)
            val steps = (to.y - from.y).toInt()
            var closedAt: Offset? = null
            for (i in 1..steps) {
                val p = from + (to - from) * (i / steps.toFloat())
                moveTo(p)
                if (!exists("Template")) { closedAt = p; break }
            }
            line("Moved in $steps steps of 1 px down toward (${to.x}, ${to.y}), the middle of Template.")
            val at = closedAt
            if (at == null) {
                line("The submenu stayed open the whole way.")
            } else {
                val overOpen = at.y >= open.top && at.y < open.bottom && at.x < open.right
                line("The submenu closed with the pointer at (${at.x}, ${at.y}), ${if (overOpen) "over Open" else "not over Open"}, before it reached the submenu (x ${template.left}).")
                assertTrue(overOpen, "the submenu closes while the pointer is over Open")
                assertTrue(at.x < template.left, "it closes before the pointer reaches the submenu")
            }
            assertEquals(false, closedAt == null, "the submenu closes on the way")
            line()
            line("Result: the first parent item the pointer crosses closes the submenu, although the pointer is moving toward it.")
            line("The IntelliJ Platform's ListPopupImpl keeps the selection while isMovingToSubmenu(e) is true.")
        }
    }
}
