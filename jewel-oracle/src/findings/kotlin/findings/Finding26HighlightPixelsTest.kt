// Finding: the indeterminate progress bar's highlight is 140 pixels wide on every display.
// IndeterminateHorizontalProgressBar draws its gradient at x = highlightWidth.value * progress, from
// x to x + highlightWidth.value, in the draw scope's pixels, so the 140 dp width is used as 140 px.
package findings

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.width
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import kotlin.test.Test
import kotlin.test.assertTrue
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.IndeterminateHorizontalProgressBar

class Finding26HighlightPixelsTest {
    /**
     * The x, in pixels, of the darkest column of a 400 dp bar at [density] on its first frame: the
     * highlight colour, which the pattern reaches one highlight width from the bar's start.
     */
    @OptIn(ExperimentalTestApi::class)
    private fun highlightAt(density: Float): Int {
        var x = -1
        runSkikoComposeUiTest(size = androidx.compose.ui.geometry.Size(420 * density, 8 * density), density = Density(density)) {
            mainClock.autoAdvance = false
            setContent { IntUiTheme(isDark = false) { Box(Modifier.fillMaxSize()) { IndeterminateHorizontalProgressBar(Modifier.width(400.dp)) } } }
            waitForIdle()
            // One frame starts the infinite transition: its progress is 0 here.
            mainClock.advanceTimeBy(16, ignoreFrameDuration = true)
            waitForIdle()
            val img = onRoot().captureToImage().toAwtImage()
            val y = (2 * density).toInt()
            fun luma(px: Int) = ((img.getRGB(px, y) shr 16) and 0xFF) + ((img.getRGB(px, y) shr 8) and 0xFF) + (img.getRGB(px, y) and 0xFF)
            // Inside the first two highlight widths at either density, clear of the rounded ends.
            x = (8 until (300 * density).toInt()).minBy { luma(it) }
        }
        return x
    }

    @Test
    fun theHighlightIs140PixelsWideAtAnyDensity() = evidence("26-highlight-pixels.txt", "Finding: the indeterminate highlight is 140 pixels wide on every display") {
        line("IndeterminateHorizontalProgressBar, 400 dp wide, light theme, first frame (progress 0).")
        line("The pattern runs from the base colour at the bar's start to the highlight one highlight width in.")
        val one = highlightAt(1f)
        val two = highlightAt(2f)
        line("Density 1: the highlight colour is darkest at x = $one px ($one dp)")
        line("Density 2: the highlight colour is darkest at x = $two px (${two / 2f} dp)")
        line("(The peak is the edge between pixels 139 and 140, which are equally dark; the first one is printed.)")
        // The highlight peaks at the edge between pixels 139 and 140, which are equally dark.
        assertTrue(one in 139..140, "at density 1 the highlight is 140 px = 140 dp in")
        assertTrue(two in 139..140, "at density 2 the highlight is still 140 px in: 70 dp, not 280 px")
        line()
        line("Result: the highlight sits 140 pixels in at both densities, so it is 140 dp wide at 1x and 70 dp at 2x.")
        line("The style's indeterminateHighlightWidth is 140 dp; the draw scope uses highlightWidth.value as pixels.")
    }
}
