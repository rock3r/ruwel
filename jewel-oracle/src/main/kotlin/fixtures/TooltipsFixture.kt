// Tooltips: the harness fixture for Jewel's Tooltip (#280), in-window as Jewel draws its popups by
// default. A light button and a dark one each have a tooltip, and so does a plain label beside the
// light button; hovering one shows its tooltip after the show delay, at the pointer. The tooltip waits on the clock, so the fixture is timed (#282).
// Rune side: rune-intui/parity/src/fixtures/tooltips.rs. Scenarios: scenarios/tooltips/.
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.defaults
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Slider
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.Tooltip
import org.jetbrains.jewel.ui.component.styling.TooltipMetrics

object TooltipsFixture : Fixture {
    override val name = "tooltips"
    override val width = 360
    override val height = 240

    override val scenes = listOf(Scene("normal"))
    override val timed = true

    private val shadow = TooltipMetrics.defaults().shadowSize.value

    /** Each tooltip, anchored to its button, and marked by its text. */
    override val popups = listOf("", "dark_").map { p -> oracle.PopupSpec("${p}tt_tip", anchor = "${p}tt_button", shadow = shadow, marker = "${p}tt_text", focusable = false) } +
        oracle.PopupSpec("tt_label_tip", anchor = "tt_label", shadow = shadow, marker = "tt_label_text", focusable = false) +
        oracle.PopupSpec("tt_slider_tip", anchor = "tt_slider", shadow = shadow, marker = "tt_slider_text", focusable = false)

    private var clicks = 0
    private var value by mutableStateOf(0.5f)

    @Composable
    private fun Half(dark: Boolean, modifier: Modifier) {
        val p = if (dark) "dark_" else ""
        IntUiTheme(isDark = dark) {
            Column(modifier.fillMaxWidth().background(JewelTheme.globalColors.panelBackground).padding(16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
                    Tooltip(tooltip = { Text("Opens the project settings", Modifier.testTag("${p}tt_text")) }) {
                        OutlinedButton({ clicks++ }, Modifier.testTag("${p}tt_button")) { Text("Settings") }
                    }
                    // Content that takes no press: a press on it hides its tooltip all the same.
                    if (!dark) Tooltip(tooltip = { Text("Explains the label in a sentence that is long enough to wrap onto a second line of its tooltip", Modifier.testTag("tt_label_text")) }) {
                        Text("Label", Modifier.testTag("tt_label"))
                    }
                }
                // A control with a drag of its own: a press on it hides its tooltip too.
                if (!dark) Tooltip(tooltip = { Text("Sets the value", Modifier.testTag("tt_slider_text")) }) {
                    Slider(value, { value = it }, Modifier.width(160.dp).testTag("tt_slider").semantics { contentDescription = "Value" })
                }
            }
        }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            Half(dark = false, Modifier.weight(1f))
            Half(dark = true, Modifier.weight(1f))
        }
    }

    override fun reset() { clicks = 0; value = 0.5f }

    override fun observe(into: JsonObjectBuilder) {
        into.put("clicks", clicks)
        into.put("value", value)
    }
}
