// Overlay scrollbars: Jewel's VerticallyScrollableContainer with a scrollbar that shows while its
// container scrolls (Int UI standalone), in a light half and a dark half. Each half has a container
// in macOS's style and one in the style of Windows and Linux, over the same ten rows. The page is
// timed (#282), for how long a scrollbar stays after the pointer leaves it (#825). A wheel takes
// time of its own, so the scroll_containers fixture scrolls one instead.
// Rune side: rune-intui/parity/src/fixtures/overlay_scrollbars.rs. Scenarios: scenarios/overlay_scrollbars/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.macOs
import org.jetbrains.jewel.intui.standalone.styling.macOsDark
import org.jetbrains.jewel.intui.standalone.styling.macOsLight
import org.jetbrains.jewel.intui.standalone.styling.windowsAndLinux
import org.jetbrains.jewel.intui.standalone.styling.windowsAndLinuxDark
import org.jetbrains.jewel.intui.standalone.styling.windowsAndLinuxLight
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.VerticallyScrollableContainer
import org.jetbrains.jewel.ui.component.styling.ScrollbarColors
import org.jetbrains.jewel.ui.component.styling.ScrollbarMetrics
import org.jetbrains.jewel.ui.component.styling.ScrollbarStyle
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility.WhenScrolling
import org.jetbrains.jewel.ui.component.styling.TrackClickBehavior.JumpToSpot

object OverlayScrollbarsFixture : Fixture {
    override val name = "overlay_scrollbars"
    override val width = 276
    override val height = 288

    override val scenes = listOf(Scene("normal"))
    override val timed = true

    @Composable
    private fun Rows(key: String, style: ScrollbarStyle) {
        VerticallyScrollableContainer(Modifier.testTag(key).size(120.dp, 120.dp), scrollState = rememberScrollState(), style = style) {
            Column(Modifier.fillMaxWidth()) {
                for (n in 1..10) {
                    Text("Row $n", Modifier.testTag("${key}_row_$n").fillMaxWidth().height(24.dp).padding(start = 8.dp))
                }
            }
        }
    }

    @Composable
    private fun Half(dark: Boolean) {
        val p = if (dark) "dark_" else ""
        IntUiTheme(isDark = dark) {
            Row(
                Modifier.fillMaxWidth().height(144.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                val (mac, other) = WhenScrolling.macOs() to WhenScrolling.windowsAndLinux()
                Rows("${p}ov_mac", if (dark) ScrollbarStyle.macOsDark(trackClickBehavior = JumpToSpot, scrollbarVisibility = mac)
                    else ScrollbarStyle.macOsLight(trackClickBehavior = JumpToSpot, scrollbarVisibility = mac))
                // Jewel's functions for this style take only an always visible scrollbar.
                Rows("${p}ov_win", ScrollbarStyle(
                    colors = if (dark) ScrollbarColors.windowsAndLinuxDark() else ScrollbarColors.windowsAndLinuxLight(),
                    metrics = ScrollbarMetrics.windowsAndLinux(),
                    trackClickBehavior = JumpToSpot,
                    scrollbarVisibility = other,
                ))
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

    override fun observe(into: JsonObjectBuilder) {}
}
