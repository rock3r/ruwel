// Segmented controls: Jewel's SegmentedControl (Int UI standalone), a light block and a dark block, each with
// an enabled control of three buttons and a disabled one of two. Rune side:
// rune-intui/parity/src/fixtures/segmented_controls.rs. Scenarios: scenarios/segmented_controls/.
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
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.SegmentedControl
import org.jetbrains.jewel.ui.component.SegmentedControlButtonData
import org.jetbrains.jewel.ui.component.Text

object SegmentedControlsFixture : Fixture {
    override val name = "segmented_controls"
    override val width = 320
    override val height = 160

    override val scenes = listOf(Scene("normal"))

    override val states = ControlStates()

    // Each block's enabled control starts on its first button. The disabled one stays on its second.
    private var light by mutableStateOf(0)
    private var dark by mutableStateOf(0)

    private val periods = listOf("Day", "Week", "Month")

    @Composable
    private fun Block(prefix: String, selected: Int, select: (Int) -> Unit) {
        Column(
            Modifier.fillMaxWidth().height(80.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                SegmentedControl(
                    periods.mapIndexed { i, label -> SegmentedControlButtonData(selected == i, { _ -> Text(label) }, { select(i) }) },
                    Modifier.testTag("${prefix}seg"),
                    interactionSource = states.source("${prefix}seg"),
                )
                SegmentedControl(
                    listOf("On", "Off").mapIndexed { i, label -> SegmentedControlButtonData(i == 1, { _ -> Text(label) }, {}) },
                    Modifier.testTag("${prefix}seg_off"), enabled = false,
                    interactionSource = states.source("${prefix}seg_off"),
                )
            }
        }
    }

    @Composable
    override fun Content() {
        // Each oracle window composes the fixture afresh, but this object lives across windows, so every
        // composition starts from the initial values, as the Rune side does (see RadiosFixture).
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("", light) { light = it } }
            IntUiTheme(isDark = true) { Block("dark_", dark) { dark = it } }
        }
    }

    override fun reset() { light = 0; dark = 0 }

    override fun observe(into: JsonObjectBuilder) {
        into.put("selected", light)
        into.put("dark_selected", dark)
    }
}
