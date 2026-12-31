// Popup menus: the harness fixture for Jewel's PopupMenu (#256), drawn inside the window as Jewel's
// popups are by default. Each half of the window, light and dark, has a button that opens a menu
// with icons, keybindings, a separator and a disabled item. The dark menu's Copy is selected, so
// it takes the focus when that menu opens. The items are built by the MenuScope
// DSL, which takes no modifier, so they have derived keys under the menu's tag (#170).
// Rune side: rune-intui/parity/src/fixtures/popup_menus.rs. Scenarios: scenarios/popup_menus/.
package fixtures

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.background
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
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.add
import oracle.merged
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.defaults
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.PopupMenu
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.separator
import org.jetbrains.jewel.ui.component.styling.PopupContainerMetrics
import org.jetbrains.jewel.ui.icon.IconKey
import org.jetbrains.jewel.ui.icons.AllIconsKeys

object PopupMenusFixture : Fixture {
    override val name = "popup_menus"
    override val width = 480
    override val height = 200

    override val scenes = listOf(Scene("normal"))

    // The buttons only: the items, which Jewel's DSL builds, take no interaction source. The runner
    // reads their hover from the semantics (`hoveredMenuItem`, #744).
    override val states = ControlStates()

    /** A menu item: its key, its text, its icon, its keybinding, and whether it is enabled. */
    private class Item(val key: String, val text: String, val icon: IconKey?, val keybinding: Set<String>?, val enabled: Boolean = true)

    private val ITEMS = listOf(
        Item("cut", "Cut", AllIconsKeys.Actions.MenuCut, setOf("⌘", "X")),
        Item("copy", "Copy", AllIconsKeys.Actions.Copy, setOf("⌘", "C")),
        null,
        Item("paste", "Paste", null, setOf("⌘", "V"), enabled = false),
        Item("select_all", "Select All", null, setOf("⌘", "A")),
    )

    private val PREFIXES = listOf("", "dark_")

    /** Each half's menu, anchored to the button that opens it, with the shadow size of Int UI's popups. */
    override val popups = PREFIXES.map { p ->
        oracle.PopupSpec("${p}menu", anchor = "${p}menu_open", shadow = PopupContainerMetrics.defaults().shadowSize.value, marker = "${p}menu_box")
    }

    /**
     * The items, by their text and keybinding, which the item merges into one name. Jewel joins a
     * keybinding's parts with nothing between them on macOS (`⌘C`), and with `+` on the other
     * systems (`⌘+C`), so the names follow the system too (#1032). The items exist only while the
     * menu is open, so they are lazy keys.
     */
    override val derivedKeys = PREFIXES.flatMap { p ->
        ITEMS.filterNotNull().map { oracle.DerivedKey("$p${it.key}", "${p}menu", "", listOfNotNull(it.text, it.keybinding?.joinToString(if (oracle.IS_MAC_OS) "" else "+")).merged(), lazy = true) }
    }

    private val open = PREFIXES.associateWith { mutableStateOf(false) }
    /** The items clicked, in order, by key. */
    private val clicked = mutableListOf<String>()
    /** How many times each menu asked to be dismissed. */
    private val dismissed = PREFIXES.associateWith { 0 }.toMutableMap()

    @Composable
    private fun Half(p: String) {
        var shown by open.getValue(p)
        Box(Modifier.width(240.dp).fillMaxHeight().background(JewelTheme.globalColors.panelBackground).padding(16.dp)) {
            // The menu's anchor is the box around the button: the button's bounds.
            Box {
                OutlinedButton({ shown = !shown }, Modifier.testTag("${p}menu_open"), interactionSource = states.source("${p}menu_open")) { Text("Edit") }
                if (shown) {
                    PopupMenu(
                        onDismissRequest = { dismissed[p] = dismissed.getValue(p) + 1; shown = false; true },
                        horizontalAlignment = Alignment.Start,
                        modifier = Modifier.testTag("${p}menu_box"),
                    ) {
                        for (item in ITEMS) {
                            if (item == null) { separator(); continue }
                            selectableItem(
                                selected = p == "dark_" && item.key == "copy",
                                iconKey = item.icon,
                                keybinding = item.keybinding,
                                onClick = { clicked += p + item.key },
                                enabled = item.enabled,
                            ) { Text(item.text) }
                        }
                    }
                }
            }
        }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        Row(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Half("") }
            IntUiTheme(isDark = true) { Half("dark_") }
        }
    }

    override fun reset() {
        open.values.forEach { it.value = false }
        clicked.clear()
        PREFIXES.forEach { dismissed[it] = 0 }
    }

    override fun observe(into: JsonObjectBuilder) {
        PREFIXES.forEach { p ->
            into.put("${p}menu_shown", open.getValue(p).value)
            into.put("${p}dismissals", dismissed.getValue(p))
        }
        into.putJsonArray("clicked") { clicked.forEach { add(it) } }
    }
}
