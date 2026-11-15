// Popup submenus in a narrow window: a harness fixture for Jewel's PopupMenu (#256) whose submenu
// fits on neither side of its item, so it is moved inside the window and covers its menu. A File
// button opens a menu whose New item opens a submenu too wide to fit beside it, then Open and Close. Its
// scenario only observes behaviour: the comparator judges the pixels of a control even where
// another popup covers it (#263), so it takes no snap with the submenu open.
// Rune side: rune-intui/src/fixtures/popup_submenus_narrow.rs. Scenarios: scenarios/popup_submenus_narrow/.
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
import org.jetbrains.jewel.ui.component.styling.PopupContainerMetrics

object PopupSubmenusNarrowFixture : Fixture {
    override val name = "popup_submenus_narrow"
    override val width = 180
    override val height = 200

    override val scenes = listOf(Scene("normal"))

    /** The menu's items, under the menu, and the submenu's, under the submenu, by key and text. */
    private val MENU = listOf("n_new" to "New", "n_open" to "Open", "n_close" to "Close")
    private val SUB = listOf("n_long1" to "Template from file", "n_long2" to "Template from Git")
    private val shadow = PopupContainerMetrics.defaults().shadowSize.value

    override val popups = listOf(
        oracle.PopupSpec("n_menu", anchor = "n_button", shadow = shadow, marker = "n_menu_box"),
        oracle.PopupSpec("n_new_menu", anchor = "n_new", shadow = shadow, marker = "n_long1"),
    )

    override val derivedKeys = MENU.map { oracle.DerivedKey(it.first, "n_menu", "", it.second, lazy = true) } +
        SUB.map { oracle.DerivedKey(it.first, "n_new_menu", "", it.second, lazy = true) }

    private val open = mutableStateOf(false)
    /** The items clicked, in order, by key. */
    private val clicked = mutableListOf<String>()
    private var dismissed = 0

    private fun MenuScope.item(item: Pair<String, String>) =
        selectableItem(selected = false, onClick = { clicked += item.first }) { Text(item.second) }

    @Composable
    override fun Content() {
        remember { reset() }
        var shown by open
        IntUiTheme(isDark = false) {
            Box(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(16.dp)) {
                Box(Modifier.align(Alignment.TopStart)) {
                    OutlinedButton({ shown = !shown }, Modifier.testTag("n_button")) { Text("File") }
                    if (shown) {
                        PopupMenu(
                            onDismissRequest = { dismissed += 1; shown = false; true },
                            horizontalAlignment = Alignment.Start,
                            modifier = Modifier.testTag("n_menu_box"),
                        ) {
                            submenu(submenu = { SUB.forEach { item(it) } }) { Text(MENU[0].second) }
                            item(MENU[1])
                            item(MENU[2])
                        }
                    }
                }
            }
        }
    }

    override fun reset() {
        open.value = false
        clicked.clear()
        dismissed = 0
    }

    override fun observe(into: JsonObjectBuilder) {
        into.put("menu_shown", open.value)
        into.put("dismissals", dismissed)
        into.putJsonArray("clicked") { clicked.forEach { add(it) } }
    }
}
