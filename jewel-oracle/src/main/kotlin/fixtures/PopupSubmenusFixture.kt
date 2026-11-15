// Popup submenus: the harness fixture for the submenus of Jewel's PopupMenu (#256), in-window as
// Jewel draws its popups by default. A File button near the window's start opens a menu whose New
// item opens a submenu, with a nested Template submenu, and a disabled Recent submenu. On the dark
// half, a Tools button near the window's end opens a menu of the same shape, whose submenus have no room at the
// end of their item and go to its start. The comparator judges the pixels of a control even where
// another popup covers it, so no submenu here covers another menu. The items are built by the MenuScope DSL, which takes no modifier, so they
// have derived keys under their popup, and each submenu's first item marks its popup.
// Rune side: rune-intui/src/fixtures/popup_submenus.rs. Scenarios: scenarios/popup_submenus/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.defaults
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.MenuScope
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.PopupMenu
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.separator
import org.jetbrains.jewel.ui.component.styling.PopupContainerMetrics

object PopupSubmenusFixture : Fixture {
    override val name = "popup_submenus"
    override val width = 520
    override val height = 240

    override val scenes = listOf(Scene("normal"))

    /**
     * One side's menu, by key and text: the button, the submenu item and its two items, the nested
     * submenu item and its two items, a plain item, the disabled submenu item and its item, and the
     * last item.
     */
    private class Side(
        val p: String, val m: String, val button: String,
        val sub: Pair<String, String>, val sub1: Pair<String, String>, val sub2: Pair<String, String>,
        val nested: Pair<String, String>, val nested1: Pair<String, String>, val nested2: Pair<String, String>,
        val plain: Pair<String, String>, val off: Pair<String, String>, val off1: Pair<String, String>, val last: Pair<String, String>,
    ) {
        val items get() = listOf(sub, plain, off, last).map { it to "${m}_menu" } + listOf(sub1, sub2, nested).map { it to "${sub.first}_menu" } +
            listOf(nested1, nested2).map { it to "${nested.first}_menu" }
    }

    private val SIDES = listOf(
        Side("", "file", "File", "new" to "New", "file" to "File", "folder" to "Folder", "template" to "Template", "kotlin" to "Kotlin",
            "java" to "Java", "open" to "Open", "recent" to "Recent", "recent_file" to "notes.txt", "close" to "Close"),
        Side("end_", "tools", "Tools", "end_export" to "Export", "end_pdf" to "PDF", "end_png" to "PNG", "end_format" to "Format",
            "end_light" to "Light theme", "end_dark" to "Dark theme", "end_print" to "Print", "end_history" to "History",
            "end_history_file" to "draft.txt", "end_quit" to "Quit"),
    )
    private val shadow = PopupContainerMetrics.defaults().shadowSize.value

    /** Each side's menu and its two submenus, each anchored to what opens it, and marked by its first item. */
    override val popups = SIDES.flatMap { s ->
        listOf(
            oracle.PopupSpec("${s.m}_menu", anchor = "${s.m}_button", shadow = shadow, marker = "${s.m}_menu_box"),
            oracle.PopupSpec("${s.sub.first}_menu", anchor = s.sub.first, shadow = shadow, marker = s.sub1.first),
            oracle.PopupSpec("${s.nested.first}_menu", anchor = s.nested.first, shadow = shadow, marker = s.nested1.first),
        )
    }

    /** Every item, by its text, under its popup; they exist only while their popup is open. */
    override val derivedKeys = SIDES.flatMap { s -> s.items.map { (item, popup) -> oracle.DerivedKey(item.first, popup, "", item.second, lazy = true) } }

    private val open = SIDES.associate { it.p to mutableStateOf(false) }
    /** The items clicked, in order, by key. */
    private val clicked = mutableListOf<String>()
    private val dismissed = SIDES.associate { it.p to 0 }.toMutableMap()
    /** The input mode of each call of either menu's onDismissRequest, in order. */
    private val modes = mutableListOf<String>()

    private fun MenuScope.item(item: Pair<String, String>) =
        selectableItem(selected = false, onClick = { clicked += item.first }) { Text(item.second) }

    @Composable
    private fun Opener(s: Side, modifier: Modifier) {
        var shown by open.getValue(s.p)
        // The menu's anchor is the box around the button: the button's bounds.
        Box(modifier) {
            OutlinedButton({ shown = !shown }, Modifier.testTag("${s.m}_button")) { Text(s.button) }
            if (shown) {
                PopupMenu(
                    onDismissRequest = { dismissed[s.p] = dismissed.getValue(s.p) + 1; modes += it.toString(); shown = false; true },
                    horizontalAlignment = Alignment.Start,
                    modifier = Modifier.testTag("${s.m}_menu_box"),
                ) {
                    submenu(submenu = {
                        item(s.sub1)
                        item(s.sub2)
                        submenu(submenu = { item(s.nested1); item(s.nested2) }) { Text(s.nested.second) }
                    }) { Text(s.sub.second) }
                    item(s.plain)
                    separator()
                    submenu(enabled = false, submenu = { item(s.off1) }) { Text(s.off.second) }
                    item(s.last)
                }
            }
        }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        Row(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) {
                Box(Modifier.weight(1f).fillMaxHeight().background(JewelTheme.globalColors.panelBackground).padding(16.dp)) {
                    Opener(SIDES[0], Modifier.align(Alignment.TopStart))
                }
            }
            IntUiTheme(isDark = true) {
                Box(Modifier.weight(1f).fillMaxHeight().background(JewelTheme.globalColors.panelBackground).padding(16.dp)) {
                    Opener(SIDES[1], Modifier.align(Alignment.TopEnd))
                }
            }
        }
    }

    override fun reset() {
        open.values.forEach { it.value = false }
        clicked.clear()
        modes.clear()
        SIDES.forEach { dismissed[it.p] = 0 }
    }

    override fun observe(into: JsonObjectBuilder) {
        SIDES.forEach { s ->
            into.put("${s.p}menu_shown", open.getValue(s.p).value)
            into.put("${s.p}dismissals", dismissed.getValue(s.p))
        }
        into.putJsonArray("clicked") { clicked.forEach { add(it) } }
        into.putJsonArray("modes") { modes.forEach { add(it) } }
    }
}
