// Overlay scroll indicators: Jewel's Modifier.scrollIndicator that shows while its content scrolls (Int
// UI standalone), in a light half and a dark half. Each half has one in macOS's style, one there that
// stays once it shows (keepVisible), and one in the style of Windows and Linux. The page is timed (#282),
// for how long the pointer rests on a track before it expands, how long it stays expanded and how long
// the thumb shows after. A wheel takes time of its own, so the scroll_indicators fixture scrolls instead.
// Rune side: rune-intui/parity/src/fixtures/overlay_indicators.rs. Scenarios: scenarios/overlay_indicators/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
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
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility.WhenScrolling
import org.jetbrains.jewel.ui.component.styling.TrackClickBehavior

@OptIn(ExperimentalJewelApi::class)
object OverlayIndicatorsFixture : Fixture {
    override val name = "overlay_indicators"
    override val width = 408
    override val height = 240

    override val scenes = listOf(Scene("normal"))
    override val timed = true

    @Composable
    private fun Rows(key: String, style: ScrollbarStyle, keepVisible: Boolean = false) {
        val state = rememberScrollState()
        Column(Modifier.testTag(key).size(120.dp, 96.dp).scrollIndicator(state, style = style, keepVisible = keepVisible).verticalScroll(state)) {
            for (n in 1..10) {
                Text("Row $n", Modifier.testTag("${key}_row_$n").fillMaxWidth().height(24.dp).padding(start = 8.dp))
            }
        }
    }

    @Composable
    private fun Half(dark: Boolean) {
        val p = if (dark) "dark_" else ""
        IntUiTheme(isDark = dark) {
            Row(
                Modifier.fillMaxWidth().height(120.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                val jump = TrackClickBehavior.JumpToSpot
                val mac = if (dark) ScrollbarStyle.macOsDark(trackClickBehavior = jump, scrollbarVisibility = WhenScrolling.macOs())
                    else ScrollbarStyle.macOsLight(trackClickBehavior = jump, scrollbarVisibility = WhenScrolling.macOs())
                Rows("${p}oi_mac", mac)
                Rows("${p}oi_keep", mac, keepVisible = true)
                // Jewel's functions for this style take only an always visible scrollbar.
                Rows("${p}oi_win", ScrollbarStyle(
                    colors = if (dark) ScrollbarColors.windowsAndLinuxDark() else ScrollbarColors.windowsAndLinuxLight(),
                    metrics = ScrollbarMetrics.windowsAndLinux(),
                    trackClickBehavior = jump,
                    scrollbarVisibility = WhenScrolling.windowsAndLinux(),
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
