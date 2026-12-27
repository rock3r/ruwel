// Selectable and toggleable icon buttons: Jewel's SelectableIconButton and ToggleableIconButton (Int UI
// standalone) with an Icon inside, a light block and a dark block. Each Icon is drawn as Jewel's showcase
// sample draws it, with the Selected hint and a stroke in the selectable (or toggleable) foreground.
// Rune side: rune-intui/parity/src/fixtures/selectable_icon_buttons.rs. Scenarios: scenarios/selectable_icon_buttons/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Icon
import org.jetbrains.jewel.ui.component.SelectableIconButton
import org.jetbrains.jewel.ui.component.ToggleableIconButton
import org.jetbrains.jewel.ui.component.styling.LocalIconButtonStyle
import org.jetbrains.jewel.ui.icon.IconKey
import org.jetbrains.jewel.ui.icons.AllIconsKeys
import org.jetbrains.jewel.ui.painter.hints.Selected
import org.jetbrains.jewel.ui.painter.hints.Stroke

object SelectableIconButtonsFixture : Fixture {
    override val name = "selectable_icon_buttons"
    override val height = 96

    override val scenes = listOf(
        Scene("normal"),
        Scene("sib_b_hovered", "sib_b"),
        Scene("sib_b_pressed", "sib_b", press = true),
        Scene("tib_hovered", "tib"),
        Scene("dark_sib_b_hovered", "dark_sib_b"),
        Scene("dark_sib_b_pressed", "dark_sib_b", press = true),
        Scene("dark_tib_hovered", "dark_tib"),
    )

    override val states = ControlStates()

    // Each block's two selectable icon buttons form a group where "a" starts selected; its toggleable
    // icon button starts off. The disabled one stays selected.
    private var light by mutableStateOf("a")
    private var dark by mutableStateOf("a")
    private var lightOn by mutableStateOf(false)
    private var darkOn by mutableStateOf(false)

    @Composable
    private fun Block(prefix: String, selected: String, select: (String) -> Unit, on: Boolean, toggle: (Boolean) -> Unit) {
        Row(
            Modifier.fillMaxWidth().height(48.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            SelectableIconButton(selected == "a", { select("a") }, Modifier.testTag("${prefix}sib_a"),
                interactionSource = states.source("${prefix}sib_a")) { state ->
                SampleIcon(AllIconsKeys.General.Settings, "Settings", state.isSelected,
                    LocalIconButtonStyle.current.colors.selectableForegroundFor(state).value)
            }
            SelectableIconButton(selected == "b", { select("b") }, Modifier.testTag("${prefix}sib_b"),
                interactionSource = states.source("${prefix}sib_b")) { state ->
                SampleIcon(AllIconsKeys.Actions.Refresh, "Refresh", state.isSelected,
                    LocalIconButtonStyle.current.colors.selectableForegroundFor(state).value)
            }
            ToggleableIconButton(on, toggle, Modifier.testTag("${prefix}tib"),
                interactionSource = states.source("${prefix}tib")) { state ->
                SampleIcon(AllIconsKeys.General.Pin, "Pin", on,
                    LocalIconButtonStyle.current.colors.toggleableForegroundFor(state).value)
            }
            SelectableIconButton(true, {}, Modifier.testTag("${prefix}sib_disabled"), enabled = false,
                interactionSource = states.source("${prefix}sib_disabled")) { state ->
                SampleIcon(AllIconsKeys.General.Settings, "Settings", state.isSelected,
                    LocalIconButtonStyle.current.colors.selectableForegroundFor(state).value)
            }
        }
    }

    // The icon as Jewel's showcase sample draws it in a selectable or toggleable icon button (Buttons.kt).
    @Composable
    private fun SampleIcon(key: IconKey, description: String, selected: Boolean, tint: Color) {
        Icon(key = key, contentDescription = description, hints = arrayOf(Selected(selected), Stroke(tint)))
    }

    @Composable
    override fun Content() {
        // Each oracle window composes the fixture afresh, but this object lives across windows, so every
        // composition starts from the initial values, as the Rune side does (see RadiosFixture).
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("", light, { light = it }, lightOn, { lightOn = it }) }
            IntUiTheme(isDark = true) { Block("dark_", dark, { dark = it }, darkOn, { darkOn = it }) }
        }
    }

    override fun reset() { light = "a"; dark = "a"; lightOn = false; darkOn = false }

    override fun observe(into: JsonObjectBuilder) {
        into.put("selected", light)
        into.put("dark_selected", dark)
        into.put("on", lightOn)
        into.put("dark_on", darkOn)
    }
}
