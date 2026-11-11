// Scrollable containers: Jewel's VerticallyScrollableContainer and HorizontallyScrollableContainer
// (Int UI standalone), a light block and a dark block. Each has a vertical container with an
// always visible scrollbar over ten rows, one with a when-scrolling scrollbar over the same rows, an
// always visible one over three rows that fit, and a horizontal one with an always visible
// scrollbar over eight columns. Rune side: rune-intui/src/fixtures/scroll_containers.rs.
// Scenarios: scenarios/scroll_containers/.
//
// The scrollbar style is macOS's with each visibility set explicitly, so the system's "Show scroll
// bars" and "Click in the scroll bar to" preferences don't change the oracle.
package fixtures

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.macOs
import org.jetbrains.jewel.intui.standalone.styling.macOsDark
import org.jetbrains.jewel.intui.standalone.styling.macOsLight
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.HorizontallyScrollableContainer
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.VerticallyScrollableContainer
import org.jetbrains.jewel.ui.component.styling.ScrollbarStyle
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility.AlwaysVisible
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility.WhenScrolling
import org.jetbrains.jewel.ui.component.styling.TrackClickBehavior

object ScrollContainersFixture : Fixture, oracle.ScrollProbe {
    override val name = "scroll_containers"
    override val width = 440
    override val height = 480

    override val scenes = listOf(Scene("normal"))

    /** Each container's scroll state, by key, and the density that turns its pixels into points. */
    private val scrollStates = linkedMapOf<String, ScrollState>()
    private var density = 1f

    @Composable
    private fun style(visibility: ScrollbarVisibility): ScrollbarStyle =
        if (JewelTheme.isDark) {
            ScrollbarStyle.macOsDark(trackClickBehavior = TrackClickBehavior.JumpToSpot, scrollbarVisibility = visibility)
        } else {
            ScrollbarStyle.macOsLight(trackClickBehavior = TrackClickBehavior.JumpToSpot, scrollbarVisibility = visibility)
        }

    /**
     * The tagged rows and columns: those the viewport shows whole at the start. Jewel's tree clips a
     * scrolled-out node's bounds to the viewport, and Rune's gives its full bounds (#181).
     */
    private const val SHOWN = 5

    private fun Modifier.tagIfShown(tag: String, n: Int) = if (n <= SHOWN) testTag(tag) else this

    @Composable
    private fun Rows(key: String, count: Int) {
        Column(Modifier.fillMaxWidth()) {
            for (n in 1..count) {
                Text("Row $n", Modifier.tagIfShown("${key}_row_$n", n).fillMaxWidth().height(24.dp).padding(start = 8.dp))
            }
        }
    }

    @Composable
    private fun Vertical(key: String, visibility: ScrollbarVisibility, rows: Int) {
        val state = rememberScrollState()
        scrollStates[key] = state
        VerticallyScrollableContainer(
            Modifier.testTag(key).size(120.dp, 120.dp),
            scrollState = state,
            style = style(visibility),
        ) { Rows(key, rows) }
    }

    @Composable
    private fun Block(prefix: String) {
        density = LocalDensity.current.density
        Column(
            Modifier.fillMaxWidth().height(240.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Vertical("${prefix}v_always", AlwaysVisible.macOs(), 10)
                Vertical("${prefix}v_when", WhenScrolling.macOs(), 10)
                Vertical("${prefix}v_short", AlwaysVisible.macOs(), 3)
            }
            val key = "${prefix}h_always"
            val state = rememberScrollState()
            scrollStates[key] = state
            HorizontallyScrollableContainer(
                Modifier.testTag(key).fillMaxWidth().height(60.dp),
                scrollState = state,
                style = style(AlwaysVisible.macOs()),
            ) {
                Row(Modifier.fillMaxHeight()) {
                    for (n in 1..8) {
                        Text("Column $n", Modifier.tagIfShown("${key}_col_$n", n).width(80.dp).fillMaxHeight().padding(start = 8.dp, top = 8.dp))
                    }
                }
            }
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

    override fun reset() {}

    override fun scrollPositions() =
        scrollStates.mapValues { (_, state) -> oracle.ScrollAt(state.value / density, state.maxValue / density) }

    /** Each container's scroll offset in points, keyed `<container>_offset`. */
    override fun observe(into: JsonObjectBuilder) {
        for ((key, state) in scrollStates) into.put("${key}_offset", state.value / density)
    }
}
