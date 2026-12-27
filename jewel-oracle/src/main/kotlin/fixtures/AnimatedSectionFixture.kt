// Animated section: a checkbox that opens a section of the app's own (#617), in a light block.
// "Show advanced settings" opens a section with one checkbox, over an "Apply" button that the section
// pushes down. The section is Compose's AnimatedVisibility on a tween, the nearest counterpart of
// Ruwel's El::keeps_motion (#443): the checkbox draws its new state at once, and the section grows in.
// The motion waits on the clock, so the fixture is timed (#282) and every snap shows it at a fixed time.
// Rune side: rune-intui/parity/src/fixtures/animated_section.rs. Scenarios: scenarios/animated_section/.
package fixtures

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.CheckboxRow
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Text

object AnimatedSectionFixture : Fixture {
    override val name = "animated_section"
    override val width = 240
    override val height = 120

    override val scenes = listOf(Scene("normal"))
    override val timed = true

    /** How long the section takes to open or close, in ms. */
    private const val MOTION_MS = 300

    private var open by mutableStateOf(false)
    private var logs by mutableStateOf(false)
    private var applies by mutableIntStateOf(0)

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Column(
                Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row { CheckboxRow("Show advanced settings", open, { open = it }, Modifier.testTag("as_toggle")) }
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    AnimatedVisibility(
                        visible = open,
                        enter = expandVertically(tween(MOTION_MS)) + fadeIn(tween(MOTION_MS)),
                        exit = shrinkVertically(tween(MOTION_MS)) + fadeOut(tween(MOTION_MS)),
                    ) {
                        Column(Modifier.padding(start = 24.dp)) {
                            Row { CheckboxRow("Write verbose logs", logs, { logs = it }, Modifier.testTag("as_logs")) }
                        }
                    }
                    OutlinedButton({ applies++ }, Modifier.testTag("as_apply")) { Text("Apply") }
                }
            }
        }
    }

    override fun reset() {
        open = false
        logs = false
        applies = 0
    }

    override fun observe(into: JsonObjectBuilder) {
        into.put("open", open)
        into.put("logs", logs)
        into.put("applies", applies)
    }
}
