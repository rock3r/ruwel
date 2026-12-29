// Combo boxes whose popup has a height limit (#1005): Jewel's ComboBox with `useIntrinsicPopupWidth`, whose popup
// scrolls content that is higher than the limit. The light one takes the limit of its style, the dark one the caller's,
// and the third one's content fits. Each list holds keyed rows of text, which take no press.
// Rune side: rune-intui/parity/src/fixtures/combo_box_heights.rs. Scenarios: scenarios/combo_box_heights/.
package fixtures

import androidx.compose.foundation.LocalScrollbarStyle
import androidx.compose.foundation.ScrollbarStyle
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.PopupProperties
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.ExperimentalJewelApi
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.Default
import org.jetbrains.jewel.intui.standalone.styling.default
import org.jetbrains.jewel.intui.standalone.styling.defaults
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.ComboBox
import org.jetbrains.jewel.ui.component.PopupManager
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.styling.ComboBoxMetrics
import org.jetbrains.jewel.ui.component.styling.ComboBoxStyle
import org.jetbrains.jewel.ui.component.styling.PopupContainerMetrics
import org.jetbrains.jewel.ui.theme.scrollbarStyle

object ComboBoxHeightsFixture : Fixture {
    override val name = "combo_box_heights"
    override val width = 288
    override val height = 300
    override val scenes = listOf(Scene("normal"))

    private val shadow = PopupContainerMetrics.defaults().shadowSize.value

    override val popups = listOf("style_limit", "fits", "caller_limit").map {
        oracle.PopupSpec("${it}_popup", anchor = it, shadow = shadow, marker = "${it}_1", focusable = false)
    }

    private val managers = mapOf("style_limit" to PopupManager(), "fits" to PopupManager(), "caller_limit" to PopupManager())

    @Composable
    private fun Rows(key: String, count: Int) {
        Column {
            for (row in 1..count) {
                Text("Row $row", Modifier.testTag("${key}_$row").height(24.dp).padding(horizontal = 8.dp))
            }
        }
    }

    /**
     * Jewel's popup draws Compose's own scrollbar, not Int UI's, with Compose's style (docs/JEWEL_FINDINGS.md). Here that
     * style has the looks of Int UI's scrollbar at rest, which Ruwel draws: on macOS the clear thumb of an overlay
     * scrollbar, which is what Rune's headless runs ask for, and elsewhere the thumb of an always visible one.
     */
    @Composable
    private fun IntUiScrollbar(content: @Composable () -> Unit) {
        val mac = System.getProperty("os.name").startsWith("Mac")
        val thumb = if (mac) Color.Transparent else JewelTheme.scrollbarStyle.colors.thumbBackground
        CompositionLocalProvider(LocalScrollbarStyle provides ScrollbarStyle(24.dp, 10.dp, RectangleShape, 0, thumb, thumb), content = content)
    }

    @OptIn(ExperimentalJewelApi::class)
    @Composable
    private fun Combo(key: String, rows: Int, isDark: Boolean, callers: Dp = Dp.Unspecified) {
        val metrics = ComboBoxMetrics.default(maxPopupHeight = 72.dp)
        IntUiScrollbar { ComboBox(
            labelContent = { Text(key, Modifier.padding(start = 9.dp)) },
            popupContent = { Rows(key, rows) },
            popupProperties = PopupProperties(focusable = false),
            onPopupKeyEvent = null,
            useIntrinsicPopupWidth = true,
            modifier = Modifier.testTag(key).width(120.dp),
            maxPopupHeight = callers,
            style = if (isDark) ComboBoxStyle.Default.dark(metrics = metrics) else ComboBoxStyle.Default.light(metrics = metrics),
            popupManager = managers.getValue(key),
        ) }
    }

    @Composable
    override fun Content() {
        // The object lives across oracle windows: start every composition with every list closed.
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) {
                Row(Modifier.fillMaxWidth().height(150.dp).background(JewelTheme.globalColors.panelBackground).padding(16.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Combo("style_limit", 6, isDark = false)
                    Combo("fits", 2, isDark = false)
                }
            }
            IntUiTheme(isDark = true) {
                Column(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(16.dp)) {
                    Combo("caller_limit", 6, isDark = true, callers = 96.dp)
                }
            }
        }
    }

    override fun reset() { managers.values.forEach { it.setPopupVisible(false) } }

    override fun observe(into: JsonObjectBuilder) {
        for ((key, manager) in managers) into.put("${key}_open", manager.isPopupVisible.value)
    }
}
