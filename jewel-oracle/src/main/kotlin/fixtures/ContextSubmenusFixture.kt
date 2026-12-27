// Context submenus: the harness fixture for the submenus of Jewel's context menu (#299). Jewel's
// ContextMenuRepresentation shows a ContextSubmenu as a menu submenu (ContextMenu.kt contextItems).
// The area fills the window less its padding, as in ContextMenusFixture, and its menu has Cut, a
// Share submenu with Link, Email and a nested More submenu holding Print, and Select All. The
// items are built by the MenuScope DSL, which takes no modifier, so they have derived keys under
// their popup, and each popup is marked by its first item (#256).
// Rune side: rune-intui/parity/src/fixtures/context_submenus.rs. Scenarios: scenarios/context_submenus/.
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
import org.jetbrains.jewel.ui.component.ContextMenuItemOption
import org.jetbrains.jewel.ui.component.ContextSubmenu
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.styling.PopupContainerMetrics
import org.jetbrains.jewel.ui.icons.AllIconsKeys

object ContextSubmenusFixture : Fixture {
    override val name = "context_submenus"
    override val width = 360
    override val height = 200

    override val scenes = listOf(Scene("normal"))

    private val shadow = PopupContainerMetrics.defaults().shadowSize.value

    /** The menu, the Share submenu and the nested More submenu, each anchored to what opens it and marked by its first item. */
    override val popups = listOf(
        oracle.PopupSpec("csm_menu", anchor = "csm_area", shadow = shadow, marker = "csm_cut"),
        oracle.PopupSpec("csm_share_menu", anchor = "csm_share", shadow = shadow, marker = "csm_link"),
        oracle.PopupSpec("csm_more_menu", anchor = "csm_more", shadow = shadow, marker = "csm_print"),
    )

    /** Every item, by its text, under its popup; they exist only while their popup is open. */
    override val derivedKeys = listOf(
        Triple("csm_cut", "csm_menu", "Cut"), Triple("csm_share", "csm_menu", "Share"), Triple("csm_select_all", "csm_menu", "Select All"),
        Triple("csm_link", "csm_share_menu", "Link"), Triple("csm_email", "csm_share_menu", "Email"), Triple("csm_more", "csm_share_menu", "More"),
        Triple("csm_print", "csm_more_menu", "Print"),
    ).map { (key, popup, text) -> oracle.DerivedKey(key, popup, "", text, lazy = true) }

    private var state = ContextMenuState()
    /** The items clicked, in order, by key. */
    private val clicked = mutableListOf<String>()

    private fun items(): List<ContextMenuItem> = listOf(
        ContextMenuItemOption(icon = AllIconsKeys.Actions.MenuCut, label = "Cut") { clicked += "csm_cut" },
        ContextSubmenu("Share") {
            listOf(
                ContextMenuItemOption(label = "Link") { clicked += "csm_link" },
                ContextMenuItemOption(label = "Email") { clicked += "csm_email" },
                ContextSubmenu("More") { listOf(ContextMenuItemOption(label = "Print") { clicked += "csm_print" }) },
            )
        },
        ContextMenuItem("Select All") { clicked += "csm_select_all" },
    )

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Box(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(16.dp)) {
                ContextMenuArea(items = ::items, state = state) {
                    Box(Modifier.fillMaxSize().testTag("csm_area")) {
                        Text("Right-click anywhere here", Modifier.padding(8.dp))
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
