// Scrollable containers: Jewel's VerticallyScrollableContainer and HorizontallyScrollableContainer
// (Int UI standalone), a light block and a dark block. Each has a vertical container with an
// always visible scrollbar over ten rows, one with a when-scrolling scrollbar over the same rows, an
// always visible one over three rows that fit, and a horizontal one with an always visible
// scrollbar over eight columns. Below both blocks, so the scenarios' places stay where they were, a
// light and a dark band each hold a vertical container over ten rows in Jewel's default style, which
// follows the system's preferences (#193). Last, a light and a dark band with a horizontal and a vertical container in a
// right-to-left layout, and one so low that the shortest thumb fills its track (#802). Rune side: rune-intui/parity/src/fixtures/scroll_containers.rs.
// Scenarios: scenarios/scroll_containers/.
//
// The scrollbar style is macOS's with each visibility and track click behaviour set explicitly (jump
// to the spot in the light block, next page in the dark one), so the system's "Show scroll bars"
// and "Click in the scroll bar to" preferences don't change those. They do change the last one.
package fixtures

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.LayoutDirection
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
import org.jetbrains.jewel.ui.theme.scrollbarStyle

object ScrollContainersFixture : Fixture, oracle.ScrollProbe {
    override val name = "scroll_containers"
    override val width = 440
    override val height = 960

    override val scenes = listOf(Scene("normal"))

    /** Each container's scroll state, by key, and the density that turns its pixels into points. */
    private val scrollStates = linkedMapOf<String, ScrollState>()
    private var density = 1f

    /** macOS's style with [visibility]. A press on the track jumps there in the light block, and pages in the dark one. */
    @Composable
    private fun style(visibility: ScrollbarVisibility): ScrollbarStyle =
        if (JewelTheme.isDark) {
            ScrollbarStyle.macOsDark(trackClickBehavior = TrackClickBehavior.NextPage, scrollbarVisibility = visibility)
        } else {
            ScrollbarStyle.macOsLight(trackClickBehavior = TrackClickBehavior.JumpToSpot, scrollbarVisibility = visibility)
        }

    @Composable
    private fun Rows(key: String, count: Int) {
        Column(Modifier.fillMaxWidth()) {
            for (n in 1..count) {
                Text("Row $n", Modifier.testTag("${key}_row_$n").fillMaxWidth().height(24.dp).padding(start = 8.dp))
            }
        }
    }

    @Composable
    private fun Columns(key: String) {
        Row(Modifier.fillMaxHeight()) {
            for (n in 1..8) {
                Text("Column $n", Modifier.testTag("${key}_col_$n").width(80.dp).fillMaxHeight().padding(start = 8.dp, top = 8.dp))
            }
        }
    }

    @Composable
    private fun Vertical(key: String, visibility: ScrollbarVisibility, rows: Int) {
        Vertical(key, style(visibility), rows)
    }

    @Composable
    private fun Vertical(key: String, style: ScrollbarStyle, rows: Int) {
        val state = rememberScrollState()
        scrollStates[key] = state
        VerticallyScrollableContainer(
            Modifier.testTag(key).size(120.dp, 120.dp),
            scrollState = state,
            style = style,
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
                Columns(key)
            }
        }
    }

    /** A band with a container in Jewel's default style: JewelTheme.scrollbarStyle, which ScrollbarHelper fills from the system. */
    @Composable
    private fun SystemBand(prefix: String) {
        Box(Modifier.fillMaxWidth().height(144.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp)) {
            Vertical("${prefix}v_system", JewelTheme.scrollbarStyle, 10)
        }
    }

    /** Containers in a right-to-left layout, whose own contents run left to right, and a low one. */
    @Composable
    private fun EdgeBand(prefix: String) {
        Row(
            Modifier.fillMaxWidth().height(96.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            In(LayoutDirection.Rtl) {
                val across = rememberScrollState()
                scrollStates["${prefix}h_rtl"] = across
                HorizontallyScrollableContainer(
                    Modifier.testTag("${prefix}h_rtl").size(160.dp, 60.dp),
                    scrollState = across,
                    style = style(AlwaysVisible.macOs()),
                ) { In(LayoutDirection.Ltr) { Columns("${prefix}h_rtl") } }
                val down = rememberScrollState()
                scrollStates["${prefix}v_rtl"] = down
                VerticallyScrollableContainer(
                    Modifier.testTag("${prefix}v_rtl").size(120.dp, 72.dp),
                    scrollState = down,
                    style = style(AlwaysVisible.macOs()),
                ) { In(LayoutDirection.Ltr) { Rows("${prefix}v_rtl", 10) } }
            }
            val low = rememberScrollState()
            scrollStates["${prefix}v_low"] = low
            VerticallyScrollableContainer(
                Modifier.testTag("${prefix}v_low").size(112.dp, 28.dp),
                scrollState = low,
                style = style(WhenScrolling.macOs()),
            ) { Rows("${prefix}v_low", 10) }
        }
    }

    @Composable
    private fun In(direction: LayoutDirection, content: @Composable () -> Unit) =
        CompositionLocalProvider(LocalLayoutDirection provides direction, content = content)

    @Composable
    override fun Content() {
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("") }
            IntUiTheme(isDark = true) { Block("dark_") }
            IntUiTheme(isDark = false) { SystemBand("") }
            IntUiTheme(isDark = true) { SystemBand("dark_") }
            IntUiTheme(isDark = false) { EdgeBand("") }
            IntUiTheme(isDark = true) { EdgeBand("dark_") }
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
