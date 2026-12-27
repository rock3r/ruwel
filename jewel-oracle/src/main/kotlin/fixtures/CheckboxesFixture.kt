// Checkboxes: Jewel's CheckboxRow, TriStateCheckboxRow, Checkbox and TriStateCheckbox (Int UI
// standalone), a light block and a dark block. The three-state checkboxes step off, indeterminate, on.
// Rune side: rune-intui/parity/src/fixtures/checkboxes.rs. Scenarios: scenarios/checkboxes/.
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
import androidx.compose.ui.state.ToggleableState
import org.jetbrains.jewel.ui.component.Checkbox
import org.jetbrains.jewel.ui.component.CheckboxRow
import org.jetbrains.jewel.ui.component.TriStateCheckbox
import org.jetbrains.jewel.ui.component.TriStateCheckboxRow

object CheckboxesFixture : Fixture {
    override val name = "checkboxes"
    override val height = 432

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
        Scene("cb_tri_hovered", "cb_tri"),
        Scene("cb_tri_pressed", "cb_tri", press = true),
        Scene("dark_cb_tri_hovered", "dark_cb_tri"),
        Scene("dark_cb_tri_pressed", "dark_cb_tri", press = true),
        Scene("cb_bare_pressed", "cb_bare", press = true),
        Scene("dark_cb_bare_tri_pressed", "dark_cb_bare_tri", press = true),
    )

    override val states = ControlStates()

    // The two enabled checkboxes of each block toggle; the disabled ones stay as they are.
    private var lightOff by mutableStateOf(false)
    private var lightOn by mutableStateOf(true)
    private var darkOff by mutableStateOf(false)
    private var darkOn by mutableStateOf(true)
    private var lightTri by mutableStateOf(ToggleableState.Indeterminate)
    private var darkTri by mutableStateOf(ToggleableState.Indeterminate)
    private var lightBare by mutableStateOf(false)
    private var darkBare by mutableStateOf(false)
    private var lightBareTri by mutableStateOf(ToggleableState.Indeterminate)
    private var darkBareTri by mutableStateOf(ToggleableState.Indeterminate)

    /** The fixture's step for a three-state checkbox, as the Rune fixture's `next`. */
    private fun next(state: ToggleableState) = when (state) {
        ToggleableState.Off -> ToggleableState.Indeterminate
        ToggleableState.Indeterminate -> ToggleableState.On
        ToggleableState.On -> ToggleableState.Off
    }

    private fun name(state: ToggleableState) = when (state) {
        ToggleableState.On -> "on"
        ToggleableState.Off -> "off"
        ToggleableState.Indeterminate -> "indeterminate"
    }

    @Composable
    private fun Block(
        prefix: String, off: Boolean, onOffChange: (Boolean) -> Unit, on: Boolean, onOnChange: (Boolean) -> Unit,
        tri: ToggleableState, onTri: () -> Unit, bare: Boolean, onBare: (Boolean) -> Unit, bareTri: ToggleableState, onBareTri: () -> Unit,
    ) {
        Column(
            Modifier.fillMaxWidth().height(216.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Row { CheckboxRow("Unchecked", off, onOffChange, Modifier.testTag("${prefix}cb_off"), interactionSource = states.source("${prefix}cb_off")) }
            Row { CheckboxRow("Checked", on, onOnChange, Modifier.testTag("${prefix}cb_on"), interactionSource = states.source("${prefix}cb_on")) }
            Row { CheckboxRow("Disabled", false, {}, Modifier.testTag("${prefix}cb_off_disabled"), enabled = false, interactionSource = states.source("${prefix}cb_off_disabled")) }
            Row { CheckboxRow("Disabled, checked", true, {}, Modifier.testTag("${prefix}cb_on_disabled"), enabled = false, interactionSource = states.source("${prefix}cb_on_disabled")) }
            Row { TriStateCheckboxRow("Some selected", tri, onTri, Modifier.testTag("${prefix}cb_tri"), interactionSource = states.source("${prefix}cb_tri")) }
            Row {
                TriStateCheckboxRow("Disabled, some selected", ToggleableState.Indeterminate, {}, Modifier.testTag("${prefix}cb_tri_disabled"),
                    enabled = false, interactionSource = states.source("${prefix}cb_tri_disabled"))
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Checkbox(bare, onBare, Modifier.testTag("${prefix}cb_bare"), interactionSource = states.source("${prefix}cb_bare"))
                TriStateCheckbox(bareTri, onBareTri, Modifier.testTag("${prefix}cb_bare_tri"), interactionSource = states.source("${prefix}cb_bare_tri"))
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
            IntUiTheme(isDark = false) {
                Block("", lightOff, { lightOff = it }, lightOn, { lightOn = it },
                    lightTri, { lightTri = next(lightTri) }, lightBare, { lightBare = it }, lightBareTri, { lightBareTri = next(lightBareTri) })
            }
            IntUiTheme(isDark = true) {
                Block("dark_", darkOff, { darkOff = it }, darkOn, { darkOn = it },
                    darkTri, { darkTri = next(darkTri) }, darkBare, { darkBare = it }, darkBareTri, { darkBareTri = next(darkBareTri) })
            }
        }
    }

    override fun reset() {
        lightOff = false; lightOn = true; darkOff = false; darkOn = true
        lightTri = ToggleableState.Indeterminate; darkTri = ToggleableState.Indeterminate
        lightBare = false; darkBare = false
        lightBareTri = ToggleableState.Indeterminate; darkBareTri = ToggleableState.Indeterminate
    }

    override fun observe(into: JsonObjectBuilder) {
        into.put("cb_off", lightOff)
        into.put("cb_on", lightOn)
        into.put("dark_cb_off", darkOff)
        into.put("dark_cb_on", darkOn)
        into.put("cb_tri", name(lightTri))
        into.put("dark_cb_tri", name(darkTri))
        into.put("cb_bare", lightBare)
        into.put("dark_cb_bare", darkBare)
        into.put("cb_bare_tri", name(lightBareTri))
        into.put("dark_cb_bare_tri", name(darkBareTri))
    }
}
