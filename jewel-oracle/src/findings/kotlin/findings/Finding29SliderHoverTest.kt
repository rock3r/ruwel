// Finding: the light slider's thumb border gets fainter on hover. SliderColors.light() sets the
// thumb border to gray(8) at rest and gray(9), a lighter grey, on hover. The test draws a real Slider,
// moves the pointer over its thumb and presses it, and reads the darkest pixel of the thumb's border.
@file:OptIn(ExperimentalTestApi::class)

package findings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SkikoComposeUiTest
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import java.awt.image.BufferedImage
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Slider

class Finding29SliderHoverTest {
    private fun luma(argb: Int) = (argb shr 16 and 255) + (argb shr 8 and 255) + (argb and 255)

    /** The thumb: the box of pixels in the thumb's fill colour, on a magenta background that no part of the slider uses. */
    private fun thumb(img: BufferedImage, fill: Int) = img.bounds { it == fill } ?: error("no thumb of ${hex(fill)}")

    /**
     * The border, which is 1 dp = 4 px wide outside the fill at density 4: the pixel 2 px outside the fill on
     * the thumb's middle row and column, on all four sides. They must agree.
     */
    private fun border(img: BufferedImage, t: IntArray): Int {
        val cx = (t[0] + t[2]) / 2
        val cy = (t[1] + t[3]) / 2
        val sides = listOf(img.getRGB(t[0] - 3, cy), img.getRGB(t[2] + 2, cy), img.getRGB(cx, t[1] - 3), img.getRGB(cx, t[3] + 2))
        assertEquals(1, sides.toSet().size, "the four sides of the border agree: ${sides.map(::hex)}")
        return sides[0]
    }

    private fun SkikoComposeUiTest.capture() = run { waitForIdle(); onRoot().captureToImage().toAwtImage() }

    private fun measure(isDark: Boolean): List<String> {
        val out = mutableListOf<String>()
        runSkikoComposeUiTest(size = androidx.compose.ui.geometry.Size(240f * 4, 40f * 4), density = Density(4f)) {
            setContent {
                IntUiTheme(isDark = isDark) {
                    Box(Modifier.fillMaxSize().background(Color.Magenta).padding(20.dp, 10.dp)) {
                        Slider(value = 0.5f, onValueChange = {}, modifier = Modifier.width(200.dp))
                    }
                }
            }
            val rest = capture()
            // The thumb fill: gray(14), #FFFFFF, in light; gray(2), #2B2D30, in dark.
            val t = thumb(rest, if (isDark) 0xFF2B2D30.toInt() else 0xFFFFFFFF.toInt())
            val centre = Offset((t[0] + t[2]) / 2f, (t[1] + t[3]) / 2f)
            out += hex(border(rest, t))
            onRoot().performMouseInput { moveTo(centre) }
            out += hex(border(capture(), t))
            // A press alone sets no pressed state: the thumb takes it from DragInteraction.Start. So press, drag
            // away and back to the same place, and read the border with the button still down.
            onRoot().performMouseInput { press(); moveBy(Offset(16f, 0f)); moveBy(Offset(-16f, 0f)) }
            out += hex(border(capture(), t))
            onRoot().performMouseInput { release() }
        }
        return out
    }

    @Test
    fun theLightThumbBorderGetsLighterOnHover() = evidence("29-slider-hover.txt", "Finding: the light slider's thumb border gets fainter on hover") {
        line("Slider (value 0.5, 200 dp) in IntUiTheme at density 4. The border is read 2 px outside the thumb fill, on all four sides.")
        line("Steps: at rest, pointer moved over the thumb (hover), mouse button pressed and dragged 4 dp away and back (pressed).")
        val light = measure(isDark = false)
        val dark = measure(isDark = true)
        line("Light: rest ${light[0]}, hovered ${light[1]}, pressed ${light[2]}")
        line("Dark:  rest ${dark[0]}, hovered ${dark[1]}, pressed ${dark[2]}")
        fun l(h: String) = luma(h.removePrefix("#").toLong(16).toInt())
        assertEquals(listOf("#FFA8ADBD", "#FFC9CCD6", "#FF818594"), light, "light: gray(8), gray(9), gray(7)")
        assertTrue(l(light[1]) > l(light[0]), "light: the hovered border is lighter than at rest, so fainter on the white thumb")
        assertTrue(l(dark[1]) > l(dark[0]), "dark: the hovered border is lighter than at rest, so stronger on the dark thumb")
        line()
        line("Result: in light, hover makes the border lighter (${light[0]} to ${light[1]}), so it fades into the white thumb,")
        line("while pressing makes it darker (${light[2]}). In dark, hover makes the border lighter too, which there makes it stronger.")
    }
}
