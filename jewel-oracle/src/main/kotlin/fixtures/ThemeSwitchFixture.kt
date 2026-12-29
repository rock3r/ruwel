// Theme switch: one window whose theme changes while it is open (#21), from light to light with a light
// header, to dark, and back to light. Each click on "Next theme" gives the whole window the next one.
// Rune side: rune-intui/parity/src/fixtures/theme_switch.rs. Scenarios: scenarios/theme_switch/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.intui.standalone.theme.darkThemeDefinition
import org.jetbrains.jewel.intui.standalone.theme.default
import org.jetbrains.jewel.intui.standalone.theme.lightThemeDefinition
import org.jetbrains.jewel.intui.window.decoratedWindow
import org.jetbrains.jewel.intui.window.styling.lightWithLightHeader
import org.jetbrains.jewel.ui.ComponentStyling
import org.jetbrains.jewel.ui.component.CheckboxRow
import org.jetbrains.jewel.ui.component.Chip
import org.jetbrains.jewel.ui.component.DefaultButton
import org.jetbrains.jewel.ui.component.ExternalLink
import org.jetbrains.jewel.ui.component.HorizontalProgressBar
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.RadioButtonRow
import org.jetbrains.jewel.ui.component.Slider
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.TextField
import org.jetbrains.jewel.window.styling.LocalTitleBarStyle
import org.jetbrains.jewel.window.styling.TitleBarStyle

object ThemeSwitchFixture : Fixture {
    override val name = "theme_switch"
    override val width = 400
    override val height = 240

    override val scenes = listOf(Scene("normal"))

    override val states = ControlStates()

    private val themes = listOf("light", "light_header", "dark")
    private var theme by mutableStateOf(0)
    private var field = TextFieldState("Notes")

    @Composable
    override fun Content() {
        remember { reset() }
        val definition = if (themes[theme] == "dark") JewelTheme.darkThemeDefinition() else JewelTheme.lightThemeDefinition()
        val styling =
            if (themes[theme] == "light_header") ComponentStyling.default().decoratedWindow(titleBarStyle = TitleBarStyle.lightWithLightHeader())
            else ComponentStyling.default().decoratedWindow()
        IntUiTheme(theme = definition, styling = styling) {
            Column(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground)) {
                // No project colour: the same colour at each stop of the gradient.
                JewelTitleBar(LocalTitleBarStyle.current, LocalTitleBarStyle.current.colors.background, "ts_title_bar") {
                    Text("Ruwel", Modifier.align(Alignment.Center).testTag("ts_title"))
                }
                Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton({ theme = (theme + 1) % themes.size }, Modifier.testTag("ts_next"), interactionSource = states.source("ts_next")) { Text("Next theme") }
                        DefaultButton({}, Modifier.testTag("ts_ok"), interactionSource = states.source("ts_ok")) { Text("OK") }
                        DefaultButton({}, Modifier.testTag("ts_off"), enabled = false, interactionSource = states.source("ts_off")) { Text("Off") }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
                        CheckboxRow("Checked", true, {}, Modifier.testTag("ts_check"), interactionSource = states.source("ts_check"))
                        RadioButtonRow("Selected", true, {}, Modifier.testTag("ts_radio"), interactionSource = states.source("ts_radio"))
                        ExternalLink("Docs", {}, Modifier.testTag("ts_link"), interactionSource = states.source("ts_link"))
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
                        Slider(0.5f, {}, Modifier.width(160.dp).testTag("ts_slider").semantics { contentDescription = "Volume" }, interactionSource = states.source("ts_slider"))
                        HorizontalProgressBar(0.3f, Modifier.testTag("ts_progress").width(120.dp))
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
                        TextField(field, Modifier.width(160.dp).testTag("ts_field"))
                        Chip(Modifier.testTag("ts_chip"), interactionSource = states.source("ts_chip"), onClick = {}) { Text("Default") }
                    }
                }
            }
        }
    }

    override fun reset() { theme = 0; field = TextFieldState("Notes") }

    override fun observe(into: JsonObjectBuilder) { into.put("theme", themes[theme]) }
}
