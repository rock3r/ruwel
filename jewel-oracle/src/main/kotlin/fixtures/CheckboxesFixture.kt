// Checkboxes: Jewel's CheckboxRow (Int UI standalone), a light block and a dark block.
// Rune side: rune-intui/src/fixtures/checkboxes.rs. Scenarios: scenarios/checkboxes/.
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
import org.jetbrains.jewel.ui.component.CheckboxRow

object CheckboxesFixture : Fixture {
    override val name = "checkboxes"
    override val height = 264

    override val scenes = listOf(
        Scene("normal"),
        Scene("cb_off_hovered", "cb_off"),
        Scene("cb_on_hovered", "cb_on"),
        Scene("cb_off_pressed", "cb_off", press = true),
        Scene("cb_on_pressed", "cb_on", press = true),
        Scene("dark_cb_off_hovered", "dark_cb_off"),
        Scene("dark_cb_on_hovered", "dark_cb_on"),
        Scene("dark_cb_off_pressed", "dark_cb_off", press = true),
        Scene("dark_cb_on_pressed", "dark_cb_on", press = true),
    )

    override val states = ControlStates()

    // The two enabled checkboxes of each block toggle; the disabled ones stay as they are.
    private var lightOff by mutableStateOf(false)
    private var lightOn by mutableStateOf(true)
    private var darkOff by mutableStateOf(false)
    private var darkOn by mutableStateOf(true)

    @Composable
    private fun Block(prefix: String, off: Boolean, onOffChange: (Boolean) -> Unit, on: Boolean, onOnChange: (Boolean) -> Unit) {
        Column(
            Modifier.fillMaxWidth().height(132.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Row { CheckboxRow("Unchecked", off, onOffChange, Modifier.testTag("${prefix}cb_off"), interactionSource = states.source("${prefix}cb_off")) }
            Row { CheckboxRow("Checked", on, onOnChange, Modifier.testTag("${prefix}cb_on"), interactionSource = states.source("${prefix}cb_on")) }
            Row { CheckboxRow("Disabled", false, {}, Modifier.testTag("${prefix}cb_off_disabled"), enabled = false, interactionSource = states.source("${prefix}cb_off_disabled")) }
            Row { CheckboxRow("Disabled, checked", true, {}, Modifier.testTag("${prefix}cb_on_disabled"), enabled = false, interactionSource = states.source("${prefix}cb_on_disabled")) }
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
            IntUiTheme(isDark = false) { Block("", lightOff, { lightOff = it }, lightOn, { lightOn = it }) }
            IntUiTheme(isDark = true) { Block("dark_", darkOff, { darkOff = it }, darkOn, { darkOn = it }) }
        }
    }

    override fun reset() { lightOff = false; lightOn = true; darkOff = false; darkOn = true }

    override fun observe(into: JsonObjectBuilder) {
        into.put("cb_off", lightOff)
        into.put("cb_on", lightOn)
        into.put("dark_cb_off", darkOff)
        into.put("dark_cb_on", darkOn)
    }
}
