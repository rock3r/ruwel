// Radios: Jewel's RadioButtonRow and RadioButton (Int UI standalone), a light block and a dark block.
// Rune side: rune-intui/parity/src/fixtures/radios.rs. Scenarios: scenarios/radios/.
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
import org.jetbrains.jewel.ui.component.RadioButton
import org.jetbrains.jewel.ui.component.RadioButtonRow

object RadiosFixture : Fixture {
    override val name = "radios"
    override val height = 320

    override val scenes = listOf(
        Scene("normal"),
        Scene("r_a_hovered", "r_a"),
        Scene("r_b_hovered", "r_b"),
        Scene("r_a_pressed", "r_a", press = true),
        Scene("r_b_pressed", "r_b", press = true),
        Scene("dark_r_a_hovered", "dark_r_a"),
        Scene("dark_r_b_hovered", "dark_r_b"),
        Scene("dark_r_a_pressed", "dark_r_a", press = true),
        Scene("dark_r_b_pressed", "dark_r_b", press = true),
    )

    override val states = ControlStates()

    // Each block's two enabled radios form a group: "b" starts selected. The disabled ones stay as they are.
    // The two radios without a label form a second group, where "b" also starts selected. Jewel's
    // RadioButton without a label drops its modifier and takes no input (docs/JEWEL_FINDINGS.md), so a
    // test tag on it never reaches the tree. A Box around each one carries the tag instead, so the
    // parity run can compare their bounds and pixels; their role and name are allowed differences.
    private var light by mutableStateOf("b")
    private var dark by mutableStateOf("b")
    private var lightBare by mutableStateOf("b")
    private var darkBare by mutableStateOf("b")

    @Composable
    private fun Block(prefix: String, selected: String, select: (String) -> Unit, bare: String, selectBare: (String) -> Unit) {
        Column(
            Modifier.fillMaxWidth().height(160.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Row { RadioButtonRow("Option A", selected == "a", { select("a") }, Modifier.testTag("${prefix}r_a"), interactionSource = states.source("${prefix}r_a")) }
            Row { RadioButtonRow("Option B", selected == "b", { select("b") }, Modifier.testTag("${prefix}r_b"), interactionSource = states.source("${prefix}r_b")) }
            Row { RadioButtonRow("Disabled", false, {}, Modifier.testTag("${prefix}r_off_disabled"), enabled = false, interactionSource = states.source("${prefix}r_off_disabled")) }
            Row { RadioButtonRow("Disabled, selected", true, {}, Modifier.testTag("${prefix}r_on_disabled"), enabled = false, interactionSource = states.source("${prefix}r_on_disabled")) }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Box(Modifier.testTag("${prefix}r_bare_a")) { RadioButton(bare == "a", { selectBare("a") }) }
                Box(Modifier.testTag("${prefix}r_bare_b")) { RadioButton(bare == "b", { selectBare("b") }) }
            }
        }
    }

    @Composable
    override fun Content() {
        // Each oracle window composes the fixture afresh, but this object lives across windows: the
        // on-screen oracle runs the scenarios before the forced-state scenes and never calls reset(),
        // so a scenario's clicks would carry into later goldens. Start every composition from the
        // initial values, as the Rune side does.
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("", light, { light = it }, lightBare, { lightBare = it }) }
            IntUiTheme(isDark = true) { Block("dark_", dark, { dark = it }, darkBare, { darkBare = it }) }
        }
    }

    override fun reset() { light = "b"; dark = "b"; lightBare = "b"; darkBare = "b" }

    override fun observe(into: JsonObjectBuilder) {
        into.put("selected", light)
        into.put("dark_selected", dark)
        into.put("bare", lightBare)
        into.put("dark_bare", darkBare)
    }
}
