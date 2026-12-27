// On/off buttons: Jewel's OnOffButton (Jewel 0.43, Int UI standalone, #445), a light block and a
// dark block, each with an on and an off button that toggle, and a disabled on and off one.
// Rune side: rune-intui/parity/src/fixtures/on_off_buttons.rs. Scenarios: scenarios/on_off_buttons/.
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
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.OnOffButton

object OnOffButtonsFixture : Fixture {
    override val name = "on_off_buttons"
    override val width = 240
    override val height = 92

    override val scenes = listOf(Scene("normal"))

    // The two enabled buttons of each block toggle; the disabled ones stay as they are.
    private var lightOn by mutableStateOf(true)
    private var lightOff by mutableStateOf(false)
    private var darkOn by mutableStateOf(true)
    private var darkOff by mutableStateOf(false)

    @Composable
    private fun Block(prefix: String, on: Boolean, onOn: (Boolean) -> Unit, off: Boolean, onOff: (Boolean) -> Unit) {
        Row(
            Modifier.fillMaxWidth().height(46.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            OnOffButton(on, onOn, Modifier.testTag("${prefix}sw_on").semantics { contentDescription = "Wi-Fi" })
            OnOffButton(off, onOff, Modifier.testTag("${prefix}sw_off").semantics { contentDescription = "Bluetooth" })
            OnOffButton(true, {}, Modifier.testTag("${prefix}sw_on_disabled").semantics { contentDescription = "Location" }, enabled = false)
            OnOffButton(false, {}, Modifier.testTag("${prefix}sw_off_disabled").semantics { contentDescription = "Hotspot" }, enabled = false)
        }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("", lightOn, { lightOn = it }, lightOff, { lightOff = it }) }
            IntUiTheme(isDark = true) { Block("dark_", darkOn, { darkOn = it }, darkOff, { darkOff = it }) }
        }
    }

    override fun reset() { lightOn = true; lightOff = false; darkOn = true; darkOff = false }

    override fun observe(into: JsonObjectBuilder) {
        into.put("sw_on", lightOn)
        into.put("sw_off", lightOff)
        into.put("dark_sw_on", darkOn)
        into.put("dark_sw_off", darkOff)
    }
}
