// Baseline row: two rows aligned by first baseline (`Modifier.alignByBaseline()`, #556), light theme
// only. The first holds texts of different sizes and a padded box around a text, which takes its
// text's baseline. The second holds components beside a text, as an app lines up a label with a
// control: a button, a text field and a link, each giving the baseline of its text. The third holds
// a checkbox beside a text.
// Rune side: rune-intui/parity/src/fixtures/baseline_row.rs.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.CheckboxRow
import org.jetbrains.jewel.ui.component.DefaultButton
import org.jetbrains.jewel.ui.component.Link
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.TextField
import org.jetbrains.jewel.ui.typography

object BaselineRowFixture : Fixture {
    override val name = "baseline_row"
    override val width = 440
    override val height = 152

    override val scenes = listOf(Scene("normal"))

    private var field = TextFieldState("Value")
    private var checked by mutableStateOf(false)

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Column(
                Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Small", Modifier.testTag("bl_small").alignByBaseline(), style = JewelTheme.typography.small)
                    Text("Title", Modifier.testTag("bl_h0").alignByBaseline(), style = JewelTheme.typography.h0TextStyle)
                    Text("Body", Modifier.testTag("bl_regular").alignByBaseline())
                    Box(Modifier.testTag("bl_box").alignByBaseline().padding(top = 6.dp)) {
                        Text("Boxed", style = JewelTheme.typography.h2TextStyle)
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Name", Modifier.testTag("blc_label").alignByBaseline())
                    DefaultButton({}, Modifier.testTag("blc_button").alignByBaseline()) { Text("Save") }
                    TextField(field, Modifier.width(80.dp).testTag("blc_field").alignByBaseline())
                    Link("Help", {}, Modifier.testTag("blc_link").alignByBaseline())
                }
                // A checkbox beside a text, apart: Rune's checkbox gives no baseline yet, and in
                // the row above it would move every control there.
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Options", Modifier.testTag("blk_label").alignByBaseline())
                    CheckboxRow("Keep", checked, { checked = it }, Modifier.testTag("blk_check").alignByBaseline())
                }
            }
        }
    }

    override fun reset() {
        field = TextFieldState("Value")
        checked = false
    }

    override fun observe(into: JsonObjectBuilder) {}
}
