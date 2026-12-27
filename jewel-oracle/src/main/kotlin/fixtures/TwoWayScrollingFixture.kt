// Two-way scrolling: Jewel's Scrollable2DContainer (Int UI standalone), in a light half and a dark
// half. Each half has a container with always visible scrollbars, one whose scrollbars show while it
// scrolls, and one in the style of Windows and Linux. Below them, all always visible: one whose
// content is only too tall, one whose content is only too wide once the vertical scrollbar takes its
// lane, and one in a right-to-left layout. The viewports end at whole cells, except the squeezed one's.
// Rune side: rune-intui/parity/src/fixtures/two_way_scrolling.rs. Scenarios: scenarios/two_way_scrolling/.
//
// The macOS style's track click behaviour is set explicitly (jump to the spot in the light half, next
// page in the dark one), so the system's preferences don't change the page.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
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
import org.jetbrains.jewel.foundation.scroll.Scroll2DState
import org.jetbrains.jewel.foundation.scroll.rememberScroll2DState
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.macOs
import org.jetbrains.jewel.intui.standalone.styling.macOsDark
import org.jetbrains.jewel.intui.standalone.styling.macOsLight
import org.jetbrains.jewel.intui.standalone.styling.windowsAndLinux
import org.jetbrains.jewel.intui.standalone.styling.windowsAndLinuxDark
import org.jetbrains.jewel.intui.standalone.styling.windowsAndLinuxLight
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Scrollable2DContainer
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.styling.ScrollbarColors
import org.jetbrains.jewel.ui.component.styling.ScrollbarMetrics
import org.jetbrains.jewel.ui.component.styling.ScrollbarStyle
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility.AlwaysVisible
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility.WhenScrolling
import org.jetbrains.jewel.ui.component.styling.TrackClickBehavior

@OptIn(ExperimentalJewelApi::class)
object TwoWayScrollingFixture : Fixture, oracle.ScrollProbe {
    override val name = "two_way_scrolling"
    override val width = 450
    override val height = 512

    override val scenes = listOf(Scene("normal"))

    /** Each container's scroll state, by key, and the density that turns its pixels into points. */
    private val scrollStates = linkedMapOf<String, Scroll2DState>()
    private var density = 1f

    @Composable
    private fun mac(visibility: ScrollbarVisibility): ScrollbarStyle =
        if (JewelTheme.isDark) {
            ScrollbarStyle.macOsDark(trackClickBehavior = TrackClickBehavior.NextPage, scrollbarVisibility = visibility)
        } else {
            ScrollbarStyle.macOsLight(trackClickBehavior = TrackClickBehavior.JumpToSpot, scrollbarVisibility = visibility)
        }

    /** A container over [columns] columns of [cell] points and eight rows of 24. */
    @Composable
    private fun Grid(key: String, style: ScrollbarStyle, width: Int, height: Int, columns: Int = 4, cell: Int = 60) {
        val state = rememberScroll2DState()
        scrollStates[key] = state
        Scrollable2DContainer(Modifier.testTag(key).size(width.dp, height.dp), scrollState = state, style = style) {
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                Column {
                    for (r in 1..8) Row {
                        for (c in 1..columns) {
                            Text("$r, $c", Modifier.testTag("${key}_${r}_$c").size(cell.dp, 24.dp).padding(start = 8.dp))
                        }
                    }
                }
            }
        }
    }

    @Composable
    private fun Half(dark: Boolean) {
        val p = if (dark) "dark_" else ""
        density = LocalDensity.current.density
        IntUiTheme(isDark = dark) {
            Column(
                Modifier.fillMaxWidth().height(256.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                val always = mac(AlwaysVisible.macOs())
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Grid("${p}xy_always", always, 134, 110)
                    Grid("${p}xy_when", mac(WhenScrolling.macOs()), 120, 96)
                    // Jewel's functions for this style take only an always visible scrollbar.
                    Grid("${p}xy_win", ScrollbarStyle(
                        colors = if (dark) ScrollbarColors.windowsAndLinuxDark() else ScrollbarColors.windowsAndLinuxLight(),
                        metrics = ScrollbarMetrics.windowsAndLinux(),
                        trackClickBehavior = TrackClickBehavior.JumpToSpot,
                        scrollbarVisibility = WhenScrolling.windowsAndLinux(),
                    ), 120, 96)
                }
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Grid("${p}xy_tall", always, 134, 96, columns = 2)
                    Grid("${p}xy_squeezed", always, 134, 110, columns = 2, cell = 65)
                    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl) {
                        Grid("${p}xy_rtl", always, 134, 110)
                    }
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

    /** Without the right-to-left containers along the horizontal axis: the runner expects a wheel to the right to go on. */
    override fun scrollPositions() = positions().filterKeys { !it.endsWith("rtl_x") }

    private fun positions() = buildMap {
        for ((key, state) in scrollStates) {
            put("${key}_x", oracle.ScrollAt(state.value.x / density, state.maxValue.x / density))
            put("${key}_y", oracle.ScrollAt(state.value.y / density, state.maxValue.y / density))
        }
    }

    /** Each container's scroll offsets in points. */
    override fun observe(into: JsonObjectBuilder) {
        for ((key, at) in positions()) into.put("${key}_offset", at.offset)
    }
}
