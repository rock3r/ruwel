// Chips: Jewel's Chip, ToggleableChip and RadioButtonChip (Int UI standalone), a light block and a dark
// block. Rune side: rune-intui/parity/src/fixtures/chips.rs. Scenarios: scenarios/chips/.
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
import org.jetbrains.jewel.ui.component.RadioButtonChip
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.ToggleableChip

object ChipsFixture : Fixture {
    override val name = "chips"
    override val width = 320
    override val height = 192

    override val scenes = listOf(
        Scene("normal"),
        Scene("chip_a_hovered", "chip_a"),
        Scene("chip_a_pressed", "chip_a", press = true),
        Scene("chip_selected_hovered", "chip_selected"),
        Scene("rchip_b_pressed", "rchip_b", press = true),
        Scene("dark_chip_a_hovered", "dark_chip_a"),
        Scene("dark_chip_a_pressed", "dark_chip_a", press = true),
        Scene("dark_rchip_b_pressed", "dark_rchip_b", press = true),
    )

    override val states = ControlStates()

    // Each block's plain chips count their clicks; its toggleable chip starts off and its radio chips
    // form a group where "a" starts selected. The disabled chip stays selected.
    private var clicks by mutableStateOf(0)
    private var light by mutableStateOf("a")
    private var dark by mutableStateOf("a")
    private var lightBold by mutableStateOf(false)
    private var darkBold by mutableStateOf(false)

    @Composable
    private fun Block(prefix: String, selected: String, select: (String) -> Unit, bold: Boolean, toggle: (Boolean) -> Unit) {
        Column(
            Modifier.fillMaxWidth().height(96.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Chip(Modifier.testTag("${prefix}chip_a"), interactionSource = states.source("${prefix}chip_a"), onClick = { clicks++ }) { Text("Default") }
                Chip(Modifier.testTag("${prefix}chip_selected"), interactionSource = states.source("${prefix}chip_selected"),
                    selected = true, onClick = { clicks++ }) { Text("Selected") }
                ToggleableChip(bold, toggle, Modifier.testTag("${prefix}tchip"), interactionSource = states.source("${prefix}tchip")) { Text("Bold") }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                RadioButtonChip(selected == "a", { select("a") }, Modifier.testTag("${prefix}rchip_a"),
                    interactionSource = states.source("${prefix}rchip_a")) { Text("Day") }
                RadioButtonChip(selected == "b", { select("b") }, Modifier.testTag("${prefix}rchip_b"),
                    interactionSource = states.source("${prefix}rchip_b")) { Text("Week") }
                Chip(Modifier.testTag("${prefix}chip_disabled"), interactionSource = states.source("${prefix}chip_disabled"),
                    enabled = false, selected = true, onClick = {}) { Text("Off") }
            }
        }
    }

    @Composable
    override fun Content() {
        // Each oracle window composes the fixture afresh, but this object lives across windows, so every
        // composition starts from the initial values, as the Rune side does (see RadiosFixture).
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("", light, { light = it }, lightBold, { lightBold = it }) }
            IntUiTheme(isDark = true) { Block("dark_", dark, { dark = it }, darkBold, { darkBold = it }) }
        }
    }

    override fun reset() { clicks = 0; light = "a"; dark = "a"; lightBold = false; darkBold = false }

    override fun observe(into: JsonObjectBuilder) {
        into.put("clicks", clicks)
        into.put("selected", light)
        into.put("dark_selected", dark)
        into.put("bold", lightBold)
        into.put("dark_bold", darkBold)
    }
}
