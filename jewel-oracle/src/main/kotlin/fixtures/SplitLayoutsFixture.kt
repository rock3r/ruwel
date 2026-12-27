// Split layouts: Jewel's HorizontalSplitLayout and VerticalSplitLayout (Int UI standalone), a light
// block and a dark block. Each has a horizontal split whose first pane is at least 80 dp wide and
// second at least 120 dp, and a vertical split whose panes are at least 40 dp tall. Jewel's divider
// does not move without minimums (docs/JEWEL_FINDINGS.md), so every split here has them. The dark
// horizontal split starts at 0.1, below its first minimum, so the observations show the fraction
// Jewel's layout writes back. Rune side:
// rune-intui/parity/src/fixtures/split_layouts.rs. Scenarios: scenarios/split_layouts/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.HorizontalSplitLayout
import org.jetbrains.jewel.ui.component.SplitLayoutState
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.VerticalSplitLayout

object SplitLayoutsFixture : Fixture {
    override val name = "split_layouts"
    override val width = 440
    override val height = 500

    override val scenes = listOf(Scene("normal"))

    /** Each split's state, by key, and whether it splits across (true) or down. */
    private val splits = linkedMapOf<String, Pair<SplitLayoutState, Boolean>>()
    private var density = 1f

    @Composable
    private fun Pane(key: String, label: String) {
        Box(Modifier.testTag(key).fillMaxSize()) { Text(label, Modifier.padding(8.dp)) }
    }

    @Composable
    private fun Block(prefix: String, across: Float) {
        density = LocalDensity.current.density
        Column(
            Modifier.fillMaxWidth().height(250.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            val acrossState = remember { SplitLayoutState(across) }
            splits["${prefix}h_split"] = acrossState to true
            HorizontalSplitLayout(
                first = { Pane("${prefix}h_first", "First") },
                second = { Pane("${prefix}h_second", "Second") },
                modifier = Modifier.testTag("${prefix}h_split").fillMaxWidth().height(100.dp),
                firstPaneMinWidth = 80.dp,
                secondPaneMinWidth = 120.dp,
                state = acrossState,
            )
            val down = remember { SplitLayoutState(0.5f) }
            splits["${prefix}v_split"] = down to false
            VerticalSplitLayout(
                first = { Pane("${prefix}v_first", "Top") },
                second = { Pane("${prefix}v_second", "Bottom") },
                modifier = Modifier.testTag("${prefix}v_split").fillMaxWidth().height(110.dp),
                firstPaneMinWidth = 40.dp,
                secondPaneMinWidth = 40.dp,
                state = down,
            )
        }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("", 0.5f) }
            IntUiTheme(isDark = true) { Block("dark_", 0.1f) }
        }
    }

    override fun reset() { splits.clear() }

    /**
     * Each split's first pane size in device pixels, keyed `<split>_first_px`: the divider position
     * that Jewel's layout writes back, times the space the panes share.
     */
    override fun observe(into: JsonObjectBuilder) {
        for ((key, split) in splits) {
            val (state, across) = split
            val size = state.layoutCoordinates?.size ?: continue
            val avail = ((if (across) size.width else size.height) - (1 * density).roundToInt()).coerceAtLeast(1)
            into.put("${key}_first_px", (avail * state.dividerPosition).roundToInt())
        }
    }
}
