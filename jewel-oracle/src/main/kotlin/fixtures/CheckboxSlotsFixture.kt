// Checkbox slots: Jewel's CheckboxRow, TriStateCheckboxRow and RadioButtonRow with content in their
// slot (#513, #440): an icon beside a label, 4 dp apart, enabled and disabled, in a light block
// and a dark block. Compares the size, the alignment and the content colour of the slot with
// Ruwel's `checkbox_with`, `tri_state_checkbox_with` and `radio_with`.
// Rune side: rune-intui/parity/src/fixtures/checkbox_slots.rs. Scenarios: scenarios/checkbox_slots/.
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
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.CheckboxRow
import org.jetbrains.jewel.ui.component.Icon
import org.jetbrains.jewel.ui.component.RadioButtonRow
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.TriStateCheckboxRow
import org.jetbrains.jewel.ui.icons.AllIconsKeys

object CheckboxSlotsFixture : Fixture {
    override val name = "checkbox_slots"
    override val width = 280
    override val height = 400

    override val scenes = listOf(Scene("normal"))

    private var notify by mutableStateOf(true)
    private var choice by mutableStateOf(0)

    /** An icon beside a label, as an app puts them in the slot. */
    @Composable
    private fun IconAndLabel(label: String) {
        Icon(AllIconsKeys.General.Add, contentDescription = null, Modifier.padding(end = 4.dp))
        Text(label)
    }

    @Composable
    private fun Block(p: String) {
        Column(
            Modifier.fillMaxWidth().height(200.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Row { CheckboxRow(notify, { notify = it }, Modifier.testTag("${p}cs_notify")) { IconAndLabel("Notify me") } }
            Row { CheckboxRow(false, {}, Modifier.testTag("${p}cs_off"), enabled = false) { IconAndLabel("Send") } }
            Row { TriStateCheckboxRow(ToggleableState.Indeterminate, {}, Modifier.testTag("${p}cs_some")) { IconAndLabel("Some") } }
            Row { RadioButtonRow(choice == 0, { choice = 0 }, Modifier.testTag("${p}cs_small")) { IconAndLabel("Small") } }
            Row { RadioButtonRow(choice == 1, { choice = 1 }, Modifier.testTag("${p}cs_large")) { IconAndLabel("Large") } }
            Row { RadioButtonRow(false, {}, Modifier.testTag("${p}cs_none"), enabled = false) { IconAndLabel("No") } }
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

    override fun reset() { notify = true; choice = 0 }

    override fun observe(into: JsonObjectBuilder) {
        into.put("notify", notify)
        into.put("choice", choice)
    }
}
