// Popups: the harness fixture for in-window popups (#206). A button opens Jewel's PopupContainer,
// drawn inside the window as Jewel's popups are by default, with three keyed buttons inside. It checks
// that the oracles dump, aim at and observe a popup's nodes; it is not a Jewel component of its own.
// Rune side: rune-intui/parity/src/fixtures/popups.rs. Scenarios: scenarios/popups/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.intui.standalone.styling.defaults
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.PopupContainer
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.styling.PopupContainerMetrics

object PopupsFixture : Fixture {
    override val name = "popups"
    override val height = 180

    override val scenes = listOf(Scene("normal"))

    override val states = ControlStates()

    /** The popup, anchored to the button that opens it, with the shadow size of Int UI's popups. */
    override val popups = listOf(oracle.PopupSpec("popup", anchor = "popup_open", shadow = PopupContainerMetrics.defaults().shadowSize.value))

    var open by mutableStateOf(false)
    var itemClicks = 0

    @Composable
    override fun Content() {
        IntUiTheme(isDark = false) {
            Box(Modifier.fillMaxSize().background(Color.White).padding(16.dp)) {
                // The popup's anchor is the box around the button: the button's bounds.
                Box {
                    OutlinedButton({ open = !open }, Modifier.testTag("popup_open"), interactionSource = states.source("popup_open")) { Text("Open") }
                    if (open) {
                        PopupContainer(onDismissRequest = { open = false }, horizontalAlignment = Alignment.Start) {
                            Column(Modifier.padding(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                OutlinedButton({ itemClicks++ }, Modifier.testTag("popup_item"), interactionSource = states.source("popup_item")) { Text("Item") }
                                OutlinedButton({}, Modifier.testTag("popup_second"), interactionSource = states.source("popup_second")) { Text("Second") }
                                OutlinedButton({}, Modifier.testTag("popup_third"), interactionSource = states.source("popup_third")) { Text("Third") }
                            }
                        }
                    }
                }
            }
        }
    }

    override fun reset() { open = false; itemClicks = 0 }

    override fun observe(into: JsonObjectBuilder) {
        into.put("popup_shown", open)
        into.put("item_clicks", itemClicks)
    }
}
