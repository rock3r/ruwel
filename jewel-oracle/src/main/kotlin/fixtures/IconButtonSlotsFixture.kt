// Icon button slots: Jewel's IconButton with more than one icon of the default size and style
// (#516, #440): an icon beside a label in its content, a 20 dp icon, the text field's icon button
// style, and a disabled one with an icon and a label, in a light block and a dark block. Compares
// Ruwel's `IconButton` builder (`content`, `icon_size`, `style`) with Jewel's.
// Rune side: rune-intui/parity/src/fixtures/icon_button_slots.rs. Scenarios: scenarios/icon_button_slots/.
package fixtures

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
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Icon
import org.jetbrains.jewel.ui.component.IconButton
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.icons.AllIconsKeys
import org.jetbrains.jewel.ui.theme.textFieldStyle

object IconButtonSlotsFixture : Fixture {
    override val name = "icon_button_slots"
    override val width = 320
    override val height = 120

    override val scenes = listOf(
        Scene("normal"),
        Scene("ibs_add_hovered", "ibs_add"),
        Scene("ibs_field_hovered", "ibs_field"),
        Scene("ibs_field_pressed", "ibs_field", press = true),
    )

    override val states = ControlStates()

    private var clicks by mutableStateOf(0)

    @Composable
    private fun IconAndLabel(label: String) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(AllIconsKeys.General.Add, contentDescription = null, Modifier.padding(end = 4.dp))
            Text(label)
        }
    }

    @Composable
    private fun Block(p: String) {
        Row(
            Modifier.fillMaxWidth().height(60.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton({ clicks++ }, Modifier.testTag("${p}ibs_add"), interactionSource = states.source("${p}ibs_add")) { IconAndLabel("Add") }
            IconButton({ clicks++ }, Modifier.testTag("${p}ibs_big"), interactionSource = states.source("${p}ibs_big")) {
                Icon(AllIconsKeys.General.Add, "Add more", Modifier.size(20.dp))
            }
            IconButton({ clicks++ }, Modifier.testTag("${p}ibs_field"), style = JewelTheme.textFieldStyle.iconButtonStyle,
                interactionSource = states.source("${p}ibs_field")) { Icon(AllIconsKeys.General.Close, "Clear") }
            IconButton({}, Modifier.testTag("${p}ibs_off"), enabled = false, interactionSource = states.source("${p}ibs_off")) { IconAndLabel("Off") }
        }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("") }
            IntUiTheme(isDark = true) { Block("dark_") }
        }
    }

    override fun reset() { clicks = 0 }

    override fun observe(into: JsonObjectBuilder) { into.put("clicks", clicks) }
}
