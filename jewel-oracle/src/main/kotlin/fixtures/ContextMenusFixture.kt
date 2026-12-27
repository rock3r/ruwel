// Context menus: the harness fixture for Jewel's context menu (#299). Jewel's IntUiTheme provides
// ContextMenuRepresentation (ContextMenu.kt), which shows the items of Compose's ContextMenuArea as a
// Jewel menu at the press point. The area fills the window less its padding, so a right-click can
// land near each edge. The menu is drawn inside the window, as Jewel's popups are by default. Its
// items are built by the MenuScope DSL, which takes no modifier, so they have derived keys under the
// menu, and an item's key marks the menu's popup (#256).
// Rune side: rune-intui/parity/src/fixtures/context_menus.rs. Scenarios: scenarios/context_menus/.
@file:OptIn(ExperimentalFoundationApi::class)

package fixtures

import androidx.compose.foundation.ContextMenuArea
import androidx.compose.foundation.ContextMenuItem
import androidx.compose.foundation.ContextMenuState
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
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
import org.jetbrains.jewel.ui.component.ContextMenuDivider
import org.jetbrains.jewel.ui.component.ContextMenuItemOption
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.styling.PopupContainerMetrics
import org.jetbrains.jewel.ui.icons.AllIconsKeys

object ContextMenusFixture : Fixture {
    override val name = "context_menus"
    override val width = 360
    override val height = 200

    override val scenes = listOf(Scene("normal"))

    /** The items, by key and text: Cut and Copy with an icon, Paste disabled, Select All plain. */
    private val ITEMS = listOf("ctx_cut" to "Cut", "ctx_copy" to "Copy", "ctx_paste" to "Paste", "ctx_select_all" to "Select All")

    /** The menu, anchored to the area it opens in; its first item marks it. */
    override val popups = listOf(
        oracle.PopupSpec("ctx_menu", anchor = "ctx_area", shadow = PopupContainerMetrics.defaults().shadowSize.value, marker = "ctx_cut"),
    )

    /** The items exist only while the menu is open, so they are lazy keys. */
    override val derivedKeys = ITEMS.map { (key, text) -> oracle.DerivedKey(key, "ctx_menu", "", text, lazy = true) }

    private var state = ContextMenuState()
    /** The items clicked, in order, by key. */
    private val clicked = mutableListOf<String>()

    private fun items(): List<ContextMenuItem> = listOf(
        ContextMenuItemOption(icon = AllIconsKeys.Actions.MenuCut, label = "Cut") { clicked += "ctx_cut" },
        ContextMenuItemOption(icon = AllIconsKeys.Actions.Copy, label = "Copy") { clicked += "ctx_copy" },
        ContextMenuDivider,
        ContextMenuItemOption(enabled = false, label = "Paste") { clicked += "ctx_paste" },
        ContextMenuItem("Select All") { clicked += "ctx_select_all" },
    )

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Box(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(16.dp)) {
                ContextMenuArea(items = ::items, state = state) {
                    Box(Modifier.fillMaxSize().testTag("ctx_area")) {
                        Text("Right-click anywhere here", Modifier.padding(8.dp))
                        // A control that can have the focus before the menu opens.
                        OutlinedButton({}, Modifier.align(Alignment.BottomCenter).padding(bottom = 8.dp).testTag("ctx_other")) { Text("Other") }
                    }
                }
            }
        }
    }

    override fun reset() {
        state = ContextMenuState()
        clicked.clear()
    }

    override fun observe(into: JsonObjectBuilder) {
        into.put("menu_shown", state.status is ContextMenuState.Status.Open)
        into.putJsonArray("clicked") { clicked.forEach { add(it) } }
    }
}
