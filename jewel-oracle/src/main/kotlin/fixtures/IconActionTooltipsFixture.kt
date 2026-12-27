// Icon action tooltips: Jewel's IconActionButton, SelectableIconActionButton and
// ToggleableIconActionButton with a tooltip (#280, step 3), a light half and a dark half, in an
// active, activation-tracking window. Each button wraps itself in Jewel's Tooltip, placed 16 pt below
// the pointer (the overloads' default FixedCursorPoint). The tooltip waits on the clock, so the
// fixture is timed (#282). Rune side: rune-intui/parity/src/fixtures/icon_action_tooltips.rs.
// Scenarios: scenarios/icon_action_tooltips/.
@file:OptIn(ExperimentalFoundationApi::class)

package fixtures

import androidx.compose.foundation.ExperimentalFoundationApi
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
import org.jetbrains.jewel.intui.standalone.styling.defaults
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.IconActionButton
import org.jetbrains.jewel.ui.component.SelectableIconActionButton
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.ToggleableIconActionButton
import org.jetbrains.jewel.ui.component.styling.TooltipMetrics
import org.jetbrains.jewel.ui.icons.AllIconsKeys

object IconActionTooltipsFixture : Fixture {
    override val name = "icon_action_tooltips"
    override val width = 240
    override val height = 200

    override val scenes = listOf(Scene("normal"))
    override val timed = true

    private val shadow = TooltipMetrics.defaults().shadowSize.value

    /** Each button's tooltip, anchored to the button, and marked by its text. */
    override val popups = listOf("", "dark_").flatMap { p ->
        listOf("settings", "list", "run").map { b -> oracle.PopupSpec("${p}iat_${b}_tip", anchor = "${p}iat_$b", shadow = shadow, marker = "${p}iat_${b}_text", focusable = false) }
    }

    private var clicks = 0
    private var selected by mutableStateOf(false)
    private var darkSelected by mutableStateOf(false)
    private var on by mutableStateOf(false)
    private var darkOn by mutableStateOf(false)

    @Composable
    private fun Half(dark: Boolean, modifier: Modifier) {
        val p = if (dark) "dark_" else ""
        IntUiTheme(isDark = dark) {
            Box(modifier.fillMaxWidth().background(JewelTheme.globalColors.panelBackground)) {
                Row(Modifier.padding(12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    IconActionButton(key = AllIconsKeys.General.Settings, contentDescription = "Settings", onClick = { clicks++ },
                        modifier = Modifier.testTag("${p}iat_settings"), tooltip = { Text("Settings", Modifier.testTag("${p}iat_settings_text")) })
                    SelectableIconActionButton(key = AllIconsKeys.Actions.ListFiles, contentDescription = "Show as list",
                        selected = if (dark) darkSelected else selected,
                        onClick = { if (dark) darkSelected = !darkSelected else selected = !selected },
                        modifier = Modifier.testTag("${p}iat_list"), tooltip = { Text("Show as list", Modifier.testTag("${p}iat_list_text")) })
                    ToggleableIconActionButton(key = AllIconsKeys.Actions.Execute, contentDescription = "Run", value = if (dark) darkOn else on,
                        onValueChange = { if (dark) darkOn = it else on = it },
                        modifier = Modifier.testTag("${p}iat_run"), tooltip = { Text("Run", Modifier.testTag("${p}iat_run_text")) })
                }
            }
        }
    }

    @Composable
    override fun Content() {
        // Each oracle window composes the fixture afresh, but this object lives across windows.
        remember { reset() }
        // An active window of an app that tracks activation, as in IconActionButtonsFixture.
        Column(Modifier.fillMaxSize().then(ActiveWindow)) {
            Half(dark = false, Modifier.weight(1f))
            Half(dark = true, Modifier.weight(1f))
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

    override fun reset() { clicks = 0; selected = false; darkSelected = false; on = false; darkOn = false }

    override fun observe(into: JsonObjectBuilder) {
        into.put("clicks", clicks)
        into.put("selected", selected)
        into.put("dark_selected", darkSelected)
        into.put("on", on)
        into.put("dark_on", darkOn)
    }
}
