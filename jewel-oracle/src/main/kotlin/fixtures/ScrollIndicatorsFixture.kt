// Scroll indicators: Jewel's Modifier.scrollIndicator (Int UI standalone), which draws a scrollbar over
// content that already scrolls, in a light half and a dark half. Each half has a column with an always
// visible indicator, one whose indicator shows while it scrolls and one in the style of Windows and
// Linux; an always visible one in a right-to-left layout, one on a lazy list that shows while it scrolls
// and a disabled one; two rows that scroll sideways, the second right to left; and a column whose content fits.
// Rune side: rune-intui/parity/src/fixtures/scroll_indicators.rs. Scenarios: scenarios/scroll_indicators/.
//
// The macOS style's track click behaviour is set explicitly (jump to the spot in the light half, next
// page in the dark one), so the system's preferences don't change the page.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.ExperimentalJewelApi
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.macOs
import org.jetbrains.jewel.intui.standalone.styling.macOsDark
import org.jetbrains.jewel.intui.standalone.styling.macOsLight
import org.jetbrains.jewel.intui.standalone.styling.windowsAndLinux
import org.jetbrains.jewel.intui.standalone.styling.windowsAndLinuxDark
import org.jetbrains.jewel.intui.standalone.styling.windowsAndLinuxLight
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.scrollIndicator
import org.jetbrains.jewel.ui.component.styling.ScrollbarColors
import org.jetbrains.jewel.ui.component.styling.ScrollbarMetrics
import org.jetbrains.jewel.ui.component.styling.ScrollbarStyle
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility.AlwaysVisible
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility.WhenScrolling
import org.jetbrains.jewel.ui.component.styling.TrackClickBehavior

@OptIn(ExperimentalJewelApi::class)
object ScrollIndicatorsFixture : Fixture, oracle.ScrollProbe {
    override val name = "scroll_indicators"
    override val width = 436
    override val height = 604

    override val scenes = listOf(Scene("normal"))

    /** Each container's scroll position in points, by key. */
    private val positions = linkedMapOf<String, () -> oracle.ScrollAt>()

    @Composable
    private fun mac(visibility: ScrollbarVisibility): ScrollbarStyle =
        if (JewelTheme.isDark) {
            ScrollbarStyle.macOsDark(trackClickBehavior = TrackClickBehavior.NextPage, scrollbarVisibility = visibility)
        } else {
            ScrollbarStyle.macOsLight(trackClickBehavior = TrackClickBehavior.JumpToSpot, scrollbarVisibility = visibility)
        }

    @Composable
    private fun rememberState(key: String): androidx.compose.foundation.ScrollState {
        val state = rememberScrollState()
        val density = LocalDensity.current.density
        positions[key] = { oracle.ScrollAt(state.value / density, state.maxValue / density) }
        return state
    }

    @Composable
    private fun Line(n: Int, modifier: Modifier) {
        Text("Row $n", modifier.fillMaxWidth().height(24.dp).padding(start = 8.dp))
    }

    /** [rows] rows of 24 points that scroll up and down. */
    @Composable
    private fun Rows(key: String, style: ScrollbarStyle, width: Int, height: Int = 96, rows: Int = 10, enabled: Boolean = true) {
        val state = rememberState(key)
        Column(Modifier.testTag(key).size(width.dp, height.dp).scrollIndicator(state, style = style, enabled = enabled).verticalScroll(state)) {
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                for (n in 1..rows) Line(n, Modifier.testTag("${key}_row_$n"))
            }
        }
    }

    /**
     * The same rows in a lazy list. Its indicator shows while it scrolls: an always visible one never lets the page
     * idle on macOS (docs/JEWEL_FINDINGS.md).
     */
    @Composable
    private fun Lazy(key: String, style: ScrollbarStyle) {
        val state = rememberLazyListState()
        val density = LocalDensity.current.density
        positions[key] = { oracle.ScrollAt(state.firstVisibleItemIndex * 24f + state.firstVisibleItemScrollOffset / density, 144f) }
        LazyColumn(Modifier.testTag(key).size(120.dp, 96.dp).scrollIndicator(state, style = style), state) {
            items(10) { Line(it + 1, Modifier.testTag("${key}_row_${it + 1}")) }
        }
    }

    /** Two rows of six cells that scroll sideways. */
    @Composable
    private fun Across(key: String, style: ScrollbarStyle) {
        val state = rememberState(key)
        Box(Modifier.testTag(key).size(134.dp, 62.dp).scrollIndicator(state, Orientation.Horizontal, style).horizontalScroll(state)) {
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                Column {
                    for (r in 1..2) Row {
                        for (c in 1..6) Text("$r, $c", Modifier.testTag("${key}_${r}_$c").size(67.dp, 24.dp).padding(start = 8.dp))
                    }
                }
            }
        }
    }

    @Composable
    private fun Half(dark: Boolean) {
        val p = if (dark) "dark_" else ""
        IntUiTheme(isDark = dark) {
            val gap = Arrangement.spacedBy(12.dp)
            Column(
                Modifier.fillMaxWidth().height(302.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
                verticalArrangement = gap,
            ) {
                val always = mac(AlwaysVisible.macOs())
                Row(horizontalArrangement = gap) {
                    Rows("${p}si_always", always, 134)
                    Rows("${p}si_when", mac(WhenScrolling.macOs()), 120)
                    // Jewel's functions for this style take only an always visible scrollbar.
                    Rows("${p}si_win", ScrollbarStyle(
                        colors = if (dark) ScrollbarColors.windowsAndLinuxDark() else ScrollbarColors.windowsAndLinuxLight(),
                        metrics = ScrollbarMetrics.windowsAndLinux(),
                        trackClickBehavior = TrackClickBehavior.JumpToSpot,
                        scrollbarVisibility = WhenScrolling.windowsAndLinux(),
                    ), 120)
                }
                Row(horizontalArrangement = gap) {
                    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl) { Rows("${p}si_rtl", always, 134) }
                    Lazy("${p}si_lazy", mac(WhenScrolling.macOs()))
                    Rows("${p}si_off", always, 120, enabled = false)
                }
                Row(horizontalArrangement = gap) {
                    Across("${p}si_across", always)
                    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl) { Across("${p}si_across_rtl", always) }
                    Rows("${p}si_fits", always, 120, height = 62, rows = 2)
                }
            }
        }
    }

    @Composable
    override fun Content() {
        Column(Modifier.fillMaxSize()) {
            Half(dark = false)
            Half(dark = true)
        }
    }

    override fun reset() {}

    /** Without the right-to-left rows: the runner expects a wheel to the right to go on. */
    override fun scrollPositions() = positions.filterKeys { !it.endsWith("across_rtl") }.mapValues { it.value() }

    /** Each container's scroll offset in points. */
    override fun observe(into: JsonObjectBuilder) {
        for ((key, at) in positions) into.put("${key}_offset", at().offset)
    }
}
