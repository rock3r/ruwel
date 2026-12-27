// A popup wider than its window (#267): a File button in a 180 pt window opens a menu of New, Open
// and a last item wider than the window, in-window as Jewel draws its popups by default. Compose
// gives a popup's content the window's size as its maximum, so the menu is as wide as the window and
// the last item's text wraps. The items have derived keys under the menu, whose first item marks it.
// Rune side: rune-intui/parity/src/fixtures/popup_wide.rs. Scenarios: scenarios/popup_wide/.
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
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.PopupMenu
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.styling.PopupContainerMetrics

object PopupWideFixture : Fixture {
    override val name = "popup_wide"
    override val width = 180
    override val height = 200

    override val scenes = listOf(Scene("normal"))

    private val ITEMS = listOf("w_new" to "New", "w_open" to "Open", "w_long" to "Another template, longer still")
    private val shadow = PopupContainerMetrics.defaults().shadowSize.value

    override val popups = listOf(oracle.PopupSpec("w_menu", anchor = "w_button", shadow = shadow, marker = "w_menu_box"))

    override val derivedKeys = ITEMS.map { oracle.DerivedKey(it.first, "w_menu", "", it.second, lazy = true) }

    private val open = mutableStateOf(false)
    /** The items clicked, in order, by key. */
    private val clicked = mutableListOf<String>()

    @Composable
    override fun Content() {
        remember { reset() }
        var shown by open
        IntUiTheme(isDark = false) {
            Box(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(16.dp)) {
                Box(Modifier.align(Alignment.TopStart)) {
                    OutlinedButton({ shown = !shown }, Modifier.testTag("w_button")) { Text("File") }
                    if (shown) {
                        PopupMenu(
                            onDismissRequest = { shown = false; true },
                            horizontalAlignment = Alignment.Start,
                            modifier = Modifier.testTag("w_menu_box"),
                        ) {
                            ITEMS.forEach { (k, text) -> selectableItem(selected = false, onClick = { clicked += k }) { Text(text) } }
                        }
                    }
                }
            }
        }
    }

    override fun reset() {
        open.value = false
        clicked.clear()
    }

    override fun observe(into: JsonObjectBuilder) {
        into.put("menu_shown", open.value)
        into.putJsonArray("clicked") { clicked.forEach { add(it) } }
    }
}
