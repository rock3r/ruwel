// Disable: a button disabled while the pointer is on it, focused or pressed, and enabled again
// (#443), in a light block. "D" while a control in the fixture has the focus disables the button,
// as an app's shortcut would, and a tap on the text "Enable", which takes no focus, enables it again.
// Jewel's hoverable, clickable and focusable end their hover, press and focus when `enabled` turns
// false. Rune side: rune-intui/parity/src/fixtures/disable.rs. Scenarios: scenarios/disable/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.DefaultButton
import org.jetbrains.jewel.ui.component.Text

object DisableFixture : Fixture {
    override val name = "disable"
    override val width = 200
    override val height = 88

    override val scenes = listOf(Scene("normal"))

    override val states = ControlStates()

    private var enabled by mutableStateOf(true)
    private var clicks by mutableIntStateOf(0)

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Column(
                Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(12.dp)
                    .onPreviewKeyEvent {
                        if (it.key == Key.D && it.type == KeyEventType.KeyDown) { enabled = false; true } else false
                    },
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                // A button to accessibility, as Rune makes any element with a press handler, but one that
                // takes no focus: a tap-only gesture, not `clickable`.
                Box(
                    Modifier.testTag("dis_enable").semantics(mergeDescendants = true) { role = Role.Button }
                        .pointerInput(Unit) { detectTapGestures { enabled = true } },
                ) { Text("Enable") }
                DefaultButton({ clicks++ }, Modifier.testTag("dis_target"), enabled = enabled, interactionSource = states.source("dis_target", enabled)) {
                    Text("Target")
                }
            }
        }
    }

    override fun reset() {
        enabled = true
        clicks = 0
    }

    override fun observe(into: JsonObjectBuilder) {
        into.put("enabled", enabled)
        into.put("clicks", clicks)
    }
}
