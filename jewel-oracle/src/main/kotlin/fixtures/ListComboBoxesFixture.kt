// List combo boxes (#237): Jewel's ListComboBox (Int UI standalone), the base ComboBox with a list of
// items in its popup, which isn't focusable. A light block with an enabled list combo box of the
// twelve months, more than its popup's ten rows so that it scrolls, and a disabled one, and a dark
// block with one near the window's bottom.
// Rune side: rune-intui/parity/src/fixtures/list_combo_boxes.rs. Scenarios: scenarios/list_combo_boxes/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.defaults
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.ListComboBox
import org.jetbrains.jewel.ui.component.styling.PopupContainerMetrics

object ListComboBoxesFixture : Fixture {
    override val name = "list_combo_boxes"
    override val height = 320

    // No hovered scene and no ControlStates: as the base combo box's, Jewel's field follows the
    // pointer with its own onHover, not through its interaction source (see ComboBoxesFixture).
    override val scenes = listOf(Scene("normal"))

    private val shadow = PopupContainerMetrics.defaults().shadowSize.value

    /**
     * The light list's popup, anchored to its field. Only it opens in the scenarios: Jewel tags every
     * list combo box's popup and list the same, so two popups can't be told apart, and the dark
     * field is checked closed (the combo_boxes fixture checks a list that opens above its field).
     */
    override val popups = listOf(oracle.PopupSpec("lcb_days_popup", anchor = "lcb_days", shadow = shadow, focusable = false))

    private val days = listOf("Monday", "Tuesday", "Wednesday", "Thursday", "Friday")
    private val months = listOf("January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December")

    /**
     * The light list's items, which Jewel's ListComboBox doesn't let the fixture tag: each is the one
     * node under the popup with no role and the day as its name, keyed `lcb_days_popup_<index>` as
     * Ruwel keys its rows. They exist only while the list is open.
     */
    override val derivedKeys = months.mapIndexed { i, m -> oracle.DerivedKey("lcb_days_popup_$i", "lcb_days_popup", "", m, lazy = true) }
    private val keys = listOf("lcb_days", "lcb_off", "dark_lcb_days")
    private val selected = keys.associateWith { mutableIntStateOf(0) }
    private val open = keys.associateWith { mutableIntStateOf(0) }

    @Composable
    private fun Combo(key: String, width: Int, enabled: Boolean = true) {
        var index by selected.getValue(key)
        var shown by open.getValue(key)
        ListComboBox(if (key == "lcb_days") months else days, index, { index = it }, Modifier.testTag(key).width(width.dp), enabled = enabled,
            onPopupVisibleChange = { shown = if (it) 1 else 0 })
    }

    @Composable
    override fun Content() {
        // The object lives across oracle windows: start every composition from the initial values.
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) {
                Row(Modifier.fillMaxWidth().height(160.dp).background(JewelTheme.globalColors.panelBackground).padding(16.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Combo("lcb_days", 120)
                    Combo("lcb_off", 80, enabled = false)
                }
            }
            IntUiTheme(isDark = true) {
                Column(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(16.dp)) {
                    Spacer(Modifier.weight(1f))
                    Combo("dark_lcb_days", 120)
                }
            }
        }
    }

    override fun reset() {
        selected.values.forEach { it.intValue = 0 }
        open.values.forEach { it.intValue = 0 }
    }

    override fun observe(into: JsonObjectBuilder) {
        for (key in keys) {
            into.put("${key}_selected", selected.getValue(key).intValue)
            into.put("${key}_open", open.getValue(key).intValue == 1)
        }
    }
}
