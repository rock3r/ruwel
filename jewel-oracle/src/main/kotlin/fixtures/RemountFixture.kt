// Remount: a focused button that leaves the composition and comes back (#555), in a light block. A
// tap on the text "Toggle", which takes no focus, removes the button and adds it back. Compose drops
// the focus of a node that leaves the composition, so the button comes back unfocused: no focus
// outline, and Enter doesn't click it. Rune side: rune-intui/parity/src/fixtures/remount.rs.
// Scenarios: scenarios/remount/.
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

object RemountFixture : Fixture {
    override val name = "remount"
    override val width = 200
    override val height = 88

    override val scenes = listOf(Scene("normal"))

    private var shown by mutableStateOf(true)
    private var clicks by mutableIntStateOf(0)

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Column(
                Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                // A button to accessibility, as Rune makes any element with a press handler, but one that
                // takes no focus: a tap-only gesture, not `clickable`.
                Box(
                    Modifier.testTag("rm_toggle").semantics(mergeDescendants = true) { role = Role.Button }
                        .pointerInput(Unit) { detectTapGestures { shown = !shown } },
                ) { Text("Toggle") }
                if (shown) DefaultButton({ clicks++ }, Modifier.testTag("rm_target")) { Text("Target") }
            }
        }
    }

    override fun reset() {
        shown = true
        clicks = 0
    }

    override fun observe(into: JsonObjectBuilder) {
        into.put("shown", shown)
        into.put("clicks", clicks)
    }
}
