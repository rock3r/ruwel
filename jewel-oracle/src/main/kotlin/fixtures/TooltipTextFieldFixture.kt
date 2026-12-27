// Tooltip text field: a Jewel TextField in a Tooltip (#285), in-window as Jewel draws its popups by
// default. A press in the field hides the tooltip, as a press on any other content of the tooltip
// area does. The field has a fixture of its own, apart from TooltipsFixture, because Ruwel's text
// field does not yet match Jewel's (#6). The tooltip waits on the clock, so the fixture is timed
// (#282). Rune side: rune-intui/parity/src/fixtures/tooltip_text_field.rs.
// Scenarios: scenarios/tooltip_text_field/.
@file:OptIn(ExperimentalFoundationApi::class)

package fixtures

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.defaults
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.TextField
import org.jetbrains.jewel.ui.component.Tooltip
import org.jetbrains.jewel.ui.component.styling.TooltipMetrics

object TooltipTextFieldFixture : Fixture {
    override val name = "tooltip_text_field"
    override val width = 240
    override val height = 120

    override val scenes = listOf(Scene("normal"))
    override val timed = true

    private val shadow = TooltipMetrics.defaults().shadowSize.value

    /** The field's tooltip, anchored to the field, and marked by its text. */
    override val popups = listOf(oracle.PopupSpec("ttf_tip", anchor = "ttf_field", shadow = shadow, marker = "ttf_text", focusable = false))

    private var field = TextFieldState("")

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Column(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(16.dp)) {
                Tooltip(tooltip = { Text("Type a name", Modifier.testTag("ttf_text")) }) {
                    TextField(field, Modifier.width(120.dp).testTag("ttf_field"))
                }
            }
        }
    }

    override fun reset() { field = TextFieldState("") }

    override fun observe(into: JsonObjectBuilder) {
        into.put("text", field.text.toString())
    }
}
