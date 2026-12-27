// Icon action buttons: Jewel's IconActionButton, SelectableIconActionButton and ToggleableIconActionButton
// (Int UI standalone, the overloads without a tooltip), a light block and a dark block, in an active,
// activation-tracking window. Rune side: rune-intui/parity/src/fixtures/icon_action_buttons.rs.
// Scenarios: scenarios/icon_action_buttons/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.modifier.ModifierLocalModifierNode
import androidx.compose.ui.modifier.modifierLocalMapOf
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.modifier.ModifierLocalActivated
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.IconActionButton
import org.jetbrains.jewel.ui.component.SelectableIconActionButton
import org.jetbrains.jewel.ui.component.ToggleableIconActionButton
import org.jetbrains.jewel.ui.icons.AllIconsKeys

object IconActionButtonsFixture : Fixture {
    override val name = "icon_action_buttons"
    override val height = 96

    override val scenes = listOf(
        Scene("normal"),
        Scene("iab_settings_hovered", "iab_settings"),
        Scene("iab_settings_pressed", "iab_settings", press = true),
        Scene("siab_b_hovered", "siab_b"),
        Scene("dark_iab_settings_hovered", "dark_iab_settings"),
        Scene("dark_siab_b_pressed", "dark_siab_b", press = true),
    )

    override val states = ControlStates()

    // Each block's two selectable icon action buttons form a group where "a" starts selected; its
    // toggleable one starts on. The disabled one stays selected.
    private var light by mutableStateOf("a")
    private var dark by mutableStateOf("a")
    private var lightOn by mutableStateOf(true)
    private var darkOn by mutableStateOf(true)

    @Composable
    private fun Block(prefix: String, selected: String, select: (String) -> Unit, on: Boolean, toggle: (Boolean) -> Unit) {
        Row(
            Modifier.fillMaxWidth().height(48.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            IconActionButton(key = AllIconsKeys.General.Settings, contentDescription = "Settings", onClick = { clicks++ },
                modifier = Modifier.testTag("${prefix}iab_settings"), interactionSource = states.source("${prefix}iab_settings"))
            SelectableIconActionButton(key = AllIconsKeys.Actions.ListFiles, contentDescription = "Show as list",
                selected = selected == "a", onClick = { select("a") },
                modifier = Modifier.testTag("${prefix}siab_a"), interactionSource = states.source("${prefix}siab_a"))
            SelectableIconActionButton(key = AllIconsKeys.Actions.ShowAsTree, contentDescription = "Show as tree",
                selected = selected == "b", onClick = { select("b") },
                modifier = Modifier.testTag("${prefix}siab_b"), interactionSource = states.source("${prefix}siab_b"))
            ToggleableIconActionButton(key = AllIconsKeys.Actions.Execute, contentDescription = "Run", value = on,
                onValueChange = toggle, modifier = Modifier.testTag("${prefix}tiab"), interactionSource = states.source("${prefix}tiab"))
            SelectableIconActionButton(key = AllIconsKeys.Actions.ListFiles, contentDescription = "Show as list",
                selected = true, onClick = {}, modifier = Modifier.testTag("${prefix}siab_disabled"), enabled = false,
                interactionSource = states.source("${prefix}siab_disabled"))
        }
    }

    private var clicks = 0

    @Composable
    override fun Content() {
        // Each oracle window composes the fixture afresh, but this object lives across windows, so every
        // composition starts from the initial values, as the Rune side does (see RadiosFixture).
        remember { reset() }
        // An active window of an app that tracks activation: what Modifier.trackWindowActivation(window)
        // provides while the window is active. The oracle's windows have no AWT window to track
        // (headless) or may not take focus (on screen), so the fixture provides the activation itself,
        // as Ruwel's side starts from Ix::tracking_activation() in an active window.
        Column(Modifier.fillMaxSize().then(ActiveWindow)) {
            IntUiTheme(isDark = false) { Block("", light, { light = it }, lightOn, { lightOn = it }) }
            IntUiTheme(isDark = true) { Block("dark_", dark, { dark = it }, darkOn, { darkOn = it }) }
        }
    }

    /** Provides Jewel's activation as true, as `TrackWindowActivationNode` does for an active window. */
    private class ActiveWindowNode : Modifier.Node(), ModifierLocalModifierNode {
        override val providedValues = modifierLocalMapOf(ModifierLocalActivated to true)
    }

    private object ActiveWindow : ModifierNodeElement<ActiveWindowNode>() {
        override fun create() = ActiveWindowNode()
        override fun update(node: ActiveWindowNode) = Unit
        override fun hashCode() = 0
        override fun equals(other: Any?) = other === this
    }

    override fun reset() { light = "a"; dark = "a"; lightOn = true; darkOn = true; clicks = 0 }

    override fun observe(into: JsonObjectBuilder) {
        into.put("selected", light)
        into.put("dark_selected", dark)
        into.put("on", lightOn)
        into.put("dark_on", darkOn)
        into.put("clicks", clicks)
    }
}
