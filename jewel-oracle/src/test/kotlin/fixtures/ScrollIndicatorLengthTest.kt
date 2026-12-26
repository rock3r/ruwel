@file:OptIn(ExperimentalTestApi::class, ExperimentalJewelApi::class)

package fixtures

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import kotlin.test.Test
import kotlin.test.assertEquals
import org.jetbrains.jewel.foundation.ExperimentalJewelApi
import org.jetbrains.jewel.intui.standalone.styling.macOs
import org.jetbrains.jewel.intui.standalone.styling.macOsLight
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.scrollIndicator
import org.jetbrains.jewel.ui.component.styling.ScrollbarStyle
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility.AlwaysVisible
import org.jetbrains.jewel.ui.component.styling.TrackClickBehavior

/**
 * How a scroll indicator's thumb takes its new length when the content's height changes. Ruwel's test is
 * `a_thumb_has_the_length_of_content_that_grew_or_shrank`, in `rune-intui/src/ruwel/scroll_indicator.rs`, on the same view.
 */
class ScrollIndicatorLengthTest {
    @Test
    fun aThumbHasItsNewLengthOneFrameAfterTheContentChanges() = runSkikoComposeUiTest(size = Size(400f, 320f), density = Density(2f)) {
        var content by mutableStateOf(192.dp)
        setContent {
            IntUiTheme(isDark = false) {
                val state = rememberScrollState()
                val style = ScrollbarStyle.macOsLight(trackClickBehavior = TrackClickBehavior.NextPage, scrollbarVisibility = AlwaysVisible.macOs())
                Box(Modifier.testTag("list").size(120.dp, 96.dp).scrollIndicator(state, style = style).verticalScroll(state)) {
                    Box(Modifier.fillMaxWidth().height(content))
                }
            }
        }
        // The thumb's pixels down the middle of the track, at 2x. The track shows at the bottom, as nothing has scrolled.
        fun length(): Int {
            val image = onNodeWithTag("list").captureToImage().toPixelMap()
            val x = image.width - 14
            val track = image[x, image.height - 8]
            return (0 until image.height).count { image[x, it] != track }
        }
        waitForIdle()
        mainClock.autoAdvance = false
        val lengths = listOf(192.dp, 288.dp, 192.dp, 196.dp).map { height ->
            content = height
            mainClock.advanceTimeByFrame()
            val first = length()
            mainClock.advanceTimeBy(2_000)
            Triple(height, first, length())
        }
        // The thumb's length in pixels one frame after the change, and once it has settled.
        val expected = listOf(Triple(192.dp, 92, 92), Triple(288.dp, 61, 61), Triple(192.dp, 92, 92), Triple(196.dp, 90, 90))
        assertEquals(expected, lengths)
    }
}
