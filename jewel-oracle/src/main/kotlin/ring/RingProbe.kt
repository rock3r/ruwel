// Draws the DefaultButton focus ring geometry two ways on a white 2x canvas, with no Jewel code:
//  A) as Jewel's drawRoundedBorder does for all-rounded shapes: drawOutline(Rounded, Stroke(2dp))
//  B) as Jewel does when a corner is square: an even-odd path of the inner and outer round rects
// Both should give the same ring. Output: out/ring/probe_stroke.png, out/ring/probe_evenodd.png.
@file:OptIn(ExperimentalTestApi::class)

package ring

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.drawOutline
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.test.*
import androidx.compose.ui.unit.Density
import java.io.File
import javax.imageio.ImageIO

fun rr(d: Float, s: Float): RoundRect { // button rect (16,16,72x28 dp, r 4) grown by d dp, in px
    val r = (4f + d) * s
    return RoundRect((16f - d) * s, (16f - d) * s, (88f + d) * s, (44f + d) * s, CornerRadius(r, r))
}

fun main(args: Array<String>) {
    val out = File(args[0]).apply { mkdirs() }
    val s = 2f
    val blue = Color(0xFF3574F0)
    for (mode in listOf("stroke", "evenodd")) {
        runSkikoComposeUiTest(size = Size(240 * s, 112 * s), density = Density(s)) {
            setContent {
                Canvas(Modifier.fillMaxSize().background(Color.White)) {
                    if (mode == "stroke") {
                        drawOutline(Outline.Rounded(rr(1.5f, s)), blue, style = Stroke(2f * s))
                    } else {
                        val p = Path().apply { fillType = PathFillType.EvenOdd; addRoundRect(rr(0.5f, s)); addRoundRect(rr(2.5f, s)) }
                        drawPath(p, blue)
                    }
                }
            }
            waitForIdle()
            ImageIO.write(onRoot().captureToImage().toAwtImage(), "png", File(out, "probe_$mode.png"))
        }
    }
}
