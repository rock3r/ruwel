// Slim buttons: Jewel's DefaultSlimButton and OutlinedSlimButton (Int UI standalone), a light block and
// a dark block. Rune side: rune-intui/parity/src/fixtures/slim_buttons.rs. Scenarios: scenarios/slim_buttons/.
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
import org.jetbrains.jewel.ui.component.DefaultSlimButton
import org.jetbrains.jewel.ui.component.OutlinedSlimButton
import org.jetbrains.jewel.ui.component.Text

object SlimButtonsFixture : Fixture {
    override val name = "slim_buttons"
    override val height = 160

    override val scenes = listOf(
        Scene("normal"),
        Scene("slim_ok_hovered", "slim_ok"),
        Scene("slim_ok_pressed", "slim_ok", press = true),
        Scene("slim_cancel_hovered", "slim_cancel"),
        Scene("slim_cancel_pressed", "slim_cancel", press = true),
        Scene("dark_slim_ok_hovered", "dark_slim_ok"),
        Scene("dark_slim_ok_pressed", "dark_slim_ok", press = true),
        Scene("dark_slim_cancel_hovered", "dark_slim_cancel"),
        Scene("dark_slim_cancel_pressed", "dark_slim_cancel", press = true),
    )

    override val states = ControlStates()

    // The fixture's counters: each enabled button counts its clicks.
    private val clicks = mutableMapOf<String, Int>()

    @Composable
    private fun Block(prefix: String) {
        Column(
            Modifier.fillMaxWidth().height(80.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                DefaultSlimButton({ clicks.merge("${prefix}slim_ok", 1, Int::plus) }, Modifier.testTag("${prefix}slim_ok"),
                    interactionSource = states.source("${prefix}slim_ok")) { Text("OK") }
                OutlinedSlimButton({ clicks.merge("${prefix}slim_cancel", 1, Int::plus) }, Modifier.testTag("${prefix}slim_cancel"),
                    interactionSource = states.source("${prefix}slim_cancel")) { Text("Cancel") }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                DefaultSlimButton({}, Modifier.testTag("${prefix}slim_ok_disabled"), enabled = false,
                    interactionSource = states.source("${prefix}slim_ok_disabled")) { Text("OK") }
                OutlinedSlimButton({}, Modifier.testTag("${prefix}slim_cancel_disabled"), enabled = false,
                    interactionSource = states.source("${prefix}slim_cancel_disabled")) { Text("Cancel") }
            }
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
        for (key in listOf("slim_ok", "slim_cancel", "dark_slim_ok", "dark_slim_cancel")) {
            into.put("clicks_$key", clicks[key] ?: 0)
        }
    }
}
