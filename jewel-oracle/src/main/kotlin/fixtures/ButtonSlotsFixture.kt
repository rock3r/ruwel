// Button slots: Jewel's DefaultButton and OutlinedButton with more than a text in their content
// (#512, #440): an icon beside a label, in a row 6 dp apart, enabled and disabled, in a light block
// and a dark block. Compares the size, the alignment and the content colour of a button's content
// slot with Ruwel's `button_with`. Rune side: rune-intui/parity/src/fixtures/button_slots.rs.
// Scenarios: scenarios/button_slots/.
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
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.DefaultButton
import org.jetbrains.jewel.ui.component.Icon
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.icons.AllIconsKeys

object ButtonSlotsFixture : Fixture {
    override val name = "button_slots"
    override val width = 360
    override val height = 240

    override val scenes = listOf(
        Scene("normal"),
        Scene("bs_run_hovered", "bs_run"),
        Scene("bs_run_pressed", "bs_run", press = true),
        Scene("bs_settings_hovered", "bs_settings"),
        Scene("bs_settings_pressed", "bs_settings", press = true),
    )

    override val states = ControlStates()

    private var run by mutableStateOf(0)
    private var settings by mutableStateOf(0)

    /** An icon beside a label, as an app puts it in a button's content. */
    @Composable
    private fun IconAndLabel(icon: org.jetbrains.jewel.ui.icon.IconKey, label: String) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(icon, contentDescription = null)
            Text(label)
        }
    }

    @Composable
    private fun Block(p: String, onRun: () -> Unit, onSettings: () -> Unit) {
        Column(
            Modifier.fillMaxWidth().height(120.dp).background(JewelTheme.globalColors.panelBackground).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                DefaultButton(onRun, Modifier.testTag("${p}bs_run"), interactionSource = states.source("${p}bs_run")) {
                    IconAndLabel(AllIconsKeys.Actions.Execute, "Run")
                }
                OutlinedButton(onSettings, Modifier.testTag("${p}bs_settings"), interactionSource = states.source("${p}bs_settings")) {
                    IconAndLabel(AllIconsKeys.General.Settings, "Settings")
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                DefaultButton({}, Modifier.testTag("${p}bs_run_disabled"), enabled = false) { IconAndLabel(AllIconsKeys.Actions.Execute, "Run") }
                OutlinedButton({}, Modifier.testTag("${p}bs_settings_disabled"), enabled = false) {
                    IconAndLabel(AllIconsKeys.General.Settings, "Settings")
                }
            }
        }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("", { run++ }, { settings++ }) }
            IntUiTheme(isDark = true) { Block("dark_", {}, {}) }
        }
    }

    override fun reset() { run = 0; settings = 0 }

    override fun observe(into: JsonObjectBuilder) {
        into.put("run", run)
        into.put("settings", settings)
    }
}
