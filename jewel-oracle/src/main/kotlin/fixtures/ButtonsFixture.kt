// Buttons: Jewel's DefaultButton and OutlinedButton (Int UI standalone, light).
// Rune side: rune-intui/parity/src/fixtures/buttons.rs. Scenarios: scenarios/buttons/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.DefaultButton
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Text

object ButtonsFixture : Fixture {
    override val name = "buttons"

    override val scenes = listOf(
        Scene("normal"),
        Scene("ok_hovered", "ok"),
        Scene("ok_pressed", "ok", press = true),
        Scene("cancel_hovered", "cancel"),
        Scene("cancel_pressed", "cancel", press = true),
    )

    override val states = ControlStates()

    var clicksOk = 0
    var clicksCancel = 0

    @Composable
    override fun Content() {
        IntUiTheme(isDark = false) {
            Column(Modifier.fillMaxSize().background(Color.White).padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    DefaultButton({ clicksOk++ }, Modifier.testTag("ok"), interactionSource = states.source("ok")) { Text("OK") }
                    OutlinedButton({ clicksCancel++ }, Modifier.testTag("cancel"), interactionSource = states.source("cancel")) { Text("Cancel") }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    DefaultButton({}, Modifier.testTag("ok_disabled"), enabled = false, interactionSource = states.source("ok_disabled")) { Text("OK") }
                    OutlinedButton({}, Modifier.testTag("cancel_disabled"), enabled = false, interactionSource = states.source("cancel_disabled")) { Text("Cancel") }
                }
            }
        }
    }

    override fun reset() { clicksOk = 0; clicksCancel = 0 }

    override fun observe(into: JsonObjectBuilder) {
        into.put("clicks_ok", clicksOk)
        into.put("clicks_cancel", clicksCancel)
    }
}
