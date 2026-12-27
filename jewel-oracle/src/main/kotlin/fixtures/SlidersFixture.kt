// Sliders: Jewel's Slider (Int UI standalone), a light block and a dark block, each with a continuous
// slider, a slider with four steps and a disabled slider. Rune side: rune-intui/parity/src/fixtures/sliders.rs.
// Scenarios: scenarios/sliders/.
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
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Slider

object SlidersFixture : Fixture {
    override val name = "sliders"
    override val width = 320
    override val height = 224

    // No pressed scene: a press alone neither presses nor focuses Jewel's slider (only its drag shows
    // the thumb pressed, and focus comes when the gesture ends). The pointer scenario captures a drag.
    override val scenes = listOf(
        Scene("normal"),
        Scene("sl_hovered", "sl"),
        Scene("dark_sl_hovered", "dark_sl"),
    )

    override val states = ControlStates()

    // Each block's continuous slider starts at a half and its stepped slider at a quarter; the
    // disabled slider stays at three quarters. `finished` counts onValueChangeFinished in both blocks.
    private var light by mutableStateOf(0.5f)
    private var lightSteps by mutableStateOf(0.25f)
    private var dark by mutableStateOf(0.5f)
    private var darkSteps by mutableStateOf(0.25f)
    private var finished by mutableStateOf(0)

    @Composable
    private fun Block(prefix: String, value: Float, set: (Float) -> Unit, steps: Float, setSteps: (Float) -> Unit) {
        Column(
            Modifier.fillMaxWidth().height(112.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Slider(value, set, Modifier.width(200.dp).testTag("${prefix}sl").semantics { contentDescription = "Volume" }, onValueChangeFinished = { finished++ },
                interactionSource = states.source("${prefix}sl"))
            Slider(steps, setSteps, Modifier.width(200.dp).testTag("${prefix}sl_steps").semantics { contentDescription = "Zoom" }, steps = 3,
                onValueChangeFinished = { finished++ }, interactionSource = states.source("${prefix}sl_steps"))
            Slider(0.75f, {}, Modifier.width(200.dp).testTag("${prefix}sl_off").semantics { contentDescription = "Balance" }, enabled = false,
                interactionSource = states.source("${prefix}sl_off"))
        }
    }

    @Composable
    override fun Content() {
        // Each oracle window composes the fixture afresh, but this object lives across windows, so every
        // composition starts from the initial values, as the Rune side does (see RadiosFixture).
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("", light, { light = it }, lightSteps, { lightSteps = it }) }
            IntUiTheme(isDark = true) { Block("dark_", dark, { dark = it }, darkSteps, { darkSteps = it }) }
        }
    }

    override fun reset() { light = 0.5f; lightSteps = 0.25f; dark = 0.5f; darkSteps = 0.25f; finished = 0 }

    // Values in thousandths, so both sides print them the same way.
    private fun milli(v: Float) = (v * 1000).roundToInt()

    override fun observe(into: JsonObjectBuilder) {
        into.put("value", milli(light))
        into.put("steps_value", milli(lightSteps))
        into.put("dark_value", milli(dark))
        into.put("dark_steps_value", milli(darkSteps))
        into.put("finished", finished)
    }
}
