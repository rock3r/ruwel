// Combo boxes (#205): Jewel's base ComboBox (Int UI standalone), with its list in an in-window
// PopupContainer. A light block with an enabled and a disabled combo box, and a dark block with one
// whose list opens below it and one near the window's bottom whose list opens above it. Each list
// holds three keyed rows of text, which take no press, so a click on one closes the list.
// Rune side: rune-intui/parity/src/fixtures/combo_boxes.rs. Scenarios: scenarios/combo_boxes/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.defaults
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.ComboBox
import org.jetbrains.jewel.ui.component.PopupManager
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.styling.PopupContainerMetrics

object ComboBoxesFixture : Fixture {
    override val name = "combo_boxes"
    override val height = 300

    // No hovered scene: Jewel's combo box field takes no hover state, and draws nothing new when hovered.
    override val scenes = listOf(Scene("normal"))

    // No ControlStates: Jewel's combo box field tracks the pointer with its own onHover, not
    // through its interaction source, so the on-screen state check's "the control under the pointer
    // is hovered" can't hold for it. Its open state and focus are compared through the observations.

    private val shadow = PopupContainerMetrics.defaults().shadowSize.value

    /**
     * Each list's popup, anchored to its field, with the shadow size of Int UI's popups, told apart by its first row. Jewel's
     * combo boxes ask for a popup that isn't focusable (ComboBox.kt:250).
     */
    override val popups = listOf(
        oracle.PopupSpec("combo_top_popup", anchor = "combo_top", shadow = shadow, marker = "combo_top_one", focusable = false),
        oracle.PopupSpec("dark_combo_top_popup", anchor = "dark_combo_top", shadow = shadow, marker = "dark_combo_top_one", focusable = false),
        oracle.PopupSpec("dark_combo_low_popup", anchor = "dark_combo_low", shadow = shadow, marker = "dark_combo_low_one", focusable = false),
    )

    private val managers = mapOf("combo_top" to PopupManager(), "combo_off" to PopupManager(), "dark_combo_top" to PopupManager(), "dark_combo_low" to PopupManager())

    /** A list of three rows of text, keyed `<key>_one`, `<key>_two` and `<key>_three`. */
    @Composable
    private fun Rows(key: String) {
        Column(Modifier.padding(vertical = 8.dp)) {
            for (row in listOf("one", "two", "three")) {
                Text(row.replaceFirstChar { it.uppercase() }, Modifier.testTag("${key}_$row").height(24.dp).padding(horizontal = 8.dp))
            }
        }
    }

    @Composable
    private fun Combo(key: String, label: String, width: Int, enabled: Boolean = true) {
        ComboBox(label, Modifier.testTag(key).width(width.dp), enabled = enabled, popupManager = managers.getValue(key)) { Rows(key) }
    }

    @Composable
    override fun Content() {
        // The object lives across oracle windows: start every composition with every list closed.
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) {
                Row(Modifier.fillMaxWidth().height(150.dp).background(JewelTheme.globalColors.panelBackground).padding(16.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Combo("combo_top", "Monday", 120)
                    Combo("combo_off", "Off", 80, enabled = false)
                }
            }
            IntUiTheme(isDark = true) {
                Column(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(16.dp)) {
                    Combo("dark_combo_top", "Tuesday", 120)
                    Spacer(Modifier.weight(1f))
                    Combo("dark_combo_low", "Friday", 120)
                }
            }
        }
    }

    override fun reset() { managers.values.forEach { it.setPopupVisible(false) } }

    override fun observe(into: JsonObjectBuilder) {
        for ((key, manager) in managers) into.put("${key}_open", manager.isPopupVisible.value)
    }
}
