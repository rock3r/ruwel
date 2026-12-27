// Chip slots: Jewel's Chip, ToggleableChip, RadioButtonChip and SegmentedControl buttons with an icon
// beside a label in their content (#514, #440), enabled and disabled, in a light block and a dark
// block. Compares the size, the alignment and the content colour of the slots with Ruwel's
// `chip_with`, `toggleable_chip_with`, `radio_button_chip_with` and `segmented_control_with`.
// Rune side: rune-intui/parity/src/fixtures/chip_slots.rs. Scenarios: scenarios/chip_slots/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Chip
import org.jetbrains.jewel.ui.component.Icon
import org.jetbrains.jewel.ui.component.RadioButtonChip
import org.jetbrains.jewel.ui.component.SegmentedControl
import org.jetbrains.jewel.ui.component.SegmentedControlButtonData
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.ToggleableChip
import org.jetbrains.jewel.ui.icons.AllIconsKeys

object ChipSlotsFixture : Fixture {
    override val name = "chip_slots"
    override val width = 440
    override val height = 200

    override val scenes = listOf(Scene("normal"))

    private var clicks by mutableStateOf(0)
    private var on by mutableStateOf(true)
    private var segment by mutableStateOf(0)

    /** An icon beside a label, as an app puts them in the content. */
    @Composable
    private fun IconAndLabel(label: String) {
        Icon(AllIconsKeys.General.Add, contentDescription = null, Modifier.padding(end = 4.dp))
        Text(label)
    }

    @Composable
    private fun Block(p: String) {
        Column(
            Modifier.fillMaxWidth().height(100.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Chip(Modifier.testTag("${p}chs_chip"), onClick = { clicks++ }) { IconAndLabel("Add") }
                ToggleableChip(on, { on = it }, Modifier.testTag("${p}chs_toggle")) { IconAndLabel("Bold") }
                RadioButtonChip(true, {}, Modifier.testTag("${p}chs_radio")) { IconAndLabel("Day") }
                Chip(Modifier.testTag("${p}chs_off"), enabled = false, onClick = {}) { IconAndLabel("Off") }
            }
            SegmentedControl(
                listOf("List", "Grid").mapIndexed { i, label ->
                    SegmentedControlButtonData(segment == i, { _ -> IconAndLabel(label) }, { segment = i })
                },
                Modifier.testTag("${p}chs_seg"),
            )
        }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("") }
            IntUiTheme(isDark = true) { Block("dark_") }
        }
    }

    override fun reset() { clicks = 0; on = true; segment = 0 }

    override fun observe(into: JsonObjectBuilder) {
        into.put("clicks", clicks)
        into.put("on", on)
        into.put("segment", segment)
    }
}
