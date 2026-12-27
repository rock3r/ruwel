// Got It timeout: the harness fixture for a Jewel GotItTooltip with a timeout (GotItTooltip.kt:299-315,
// jewel-ui 0.42): it shows no buttons, and it is dismissed once it has shown that long. An outlined
// button opens a tooltip with a 2 s timeout below it; onShow and onDismiss go into the log. The
// tooltip waits on the clock, so the fixture is timed (#282).
// Rune side: rune-intui/parity/src/fixtures/got_it_timeout.rs. Scenarios: scenarios/got_it_timeout/.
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
import androidx.compose.ui.unit.dp
import kotlin.time.Duration.Companion.seconds
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.gotit.GotItButton
import org.jetbrains.jewel.ui.component.gotit.GotItButtons
import org.jetbrains.jewel.ui.component.gotit.GotItTooltip

object GotItTimeoutFixture : Fixture {
    override val name = "got_it_timeout"
    override val width = 360
    override val height = 160

    override val scenes = listOf(Scene("normal"))
    override val timed = true

    private const val BODY = "Press Tab to move to the next field."

    override val popups = listOf(
        oracle.PopupSpec("git_tip", anchor = "git_open", shadow = 1f, marker = "git_box", focusable = false),
    )

    override val derivedKeys = listOf(oracle.DerivedKey("git_body", "git_tip", "", BODY, lazy = true))

    private var shown by mutableStateOf(false)
    /** What ran, in order: `shown` and `dismissed`, and the Got It button's action if it ever showed. */
    private val log = mutableListOf<String>()

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Box(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground)) {
                Box(Modifier.offset(20.dp, 20.dp)) {
                    GotItTooltip(
                        text = BODY,
                        visible = shown,
                        onDismiss = { log += "dismissed"; shown = false },
                        modifier = Modifier.testTag("git_box"),
                        // Jewel hides the buttons when a timeout is set: this one never shows.
                        buttons = GotItButtons(GotItButton("Got It") { log += "primary" }),
                        timeout = 2.seconds,
                        onShow = { log += "shown" },
                    ) {
                        OutlinedButton({ shown = !shown }, Modifier.testTag("git_open")) { Text("Timed") }
                    }
                }
            }
        }
    }

    override fun reset() {
        shown = false
        log.clear()
    }

    override fun observe(into: JsonObjectBuilder) {
        into.put("git_shown", shown)
        into.putJsonArray("log") { log.forEach { add(it) } }
    }
}
