// Icon buttons: Jewel's IconButton (Int UI standalone) with an Icon inside, a light block and a dark
// block. Rune side: rune-intui/parity/src/fixtures/icon_buttons.rs. Scenarios: scenarios/icon_buttons/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Icon
import org.jetbrains.jewel.ui.component.IconButton
import org.jetbrains.jewel.ui.icon.IconKey
import org.jetbrains.jewel.ui.icons.AllIconsKeys

object IconButtonsFixture : Fixture {
    override val name = "icon_buttons"
    override val height = 96

    override val scenes = listOf(
        Scene("normal"),
        Scene("ib_settings_hovered", "ib_settings"),
        Scene("ib_settings_pressed", "ib_settings", press = true),
        Scene("ib_refresh_hovered", "ib_refresh"),
        Scene("dark_ib_settings_hovered", "dark_ib_settings"),
        Scene("dark_ib_settings_pressed", "dark_ib_settings", press = true),
        Scene("dark_ib_refresh_hovered", "dark_ib_refresh"),
    )

    override val states = ControlStates()

    // The fixture's counters: each enabled icon button counts its clicks.
    private val clicks = mutableMapOf<String, Int>()

    @Composable
    private fun Button(key: String, icon: IconKey, label: String, enabled: Boolean = true) {
        IconButton({ clicks.merge(key, 1, Int::plus) }, Modifier.testTag(key), enabled = enabled,
            interactionSource = states.source(key)) { _ -> Icon(icon, contentDescription = label) }
    }

    @Composable
    private fun Block(prefix: String) {
        Row(
            Modifier.fillMaxWidth().height(48.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Button("${prefix}ib_settings", AllIconsKeys.General.Settings, "Settings")
            Button("${prefix}ib_refresh", AllIconsKeys.Actions.Refresh, "Refresh")
            Button("${prefix}ib_disabled", AllIconsKeys.Actions.Execute, "Run", enabled = false)
        }
    }

    @Composable
    override fun Content() {
        // Each oracle window composes the fixture afresh, but this object lives across windows, so every
        // composition starts from no clicks, as the Rune side does (see RadiosFixture).
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("") }
            IntUiTheme(isDark = true) { Block("dark_") }
        }
    }

    override fun reset() { clicks.clear() }

    override fun observe(into: JsonObjectBuilder) {
        for (key in listOf("ib_settings", "ib_refresh", "dark_ib_settings", "dark_ib_refresh")) {
            into.put("clicks_$key", clicks[key] ?: 0)
        }
    }
}
