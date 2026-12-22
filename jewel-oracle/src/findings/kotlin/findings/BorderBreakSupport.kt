// Helpers for BorderBreakTest: an element with a border on a white page, rendered headless.
@file:OptIn(ExperimentalTestApi::class)

package findings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import java.awt.image.BufferedImage
import java.io.File
import javax.imageio.ImageIO

const val BB_MARGIN = 20

/** An element of [w] x [h] dp with [mods], 20 dp from the edge of a white [w + 40] x [h + 40] dp page. */
fun renderElement(w: Dp, h: Dp, density: Float, mods: Modifier): BufferedImage =
    renderCompose((w.value + 2 * BB_MARGIN).toInt(), (h.value + 2 * BB_MARGIN).toInt(), density) {
        page(w, h, mods)
    }

@Composable
fun page(w: Dp, h: Dp, mods: Modifier) {
    Box(Modifier.fillMaxSize().background(Color.White).padding(BB_MARGIN.dp)) { Box(Modifier.size(w, h).then(mods)) }
}

/** The element's pixel origin on the page at [density]. */
fun origin(density: Float) = Math.round(BB_MARGIN * density)

fun BufferedImage.rgb(x: Int, y: Int): IntArray {
    if (x < 0 || y < 0 || x >= width || y >= height) return intArrayOf(255, 255, 255)
    val p = getRGB(x, y)
    return intArrayOf(p shr 16 and 255, p shr 8 and 255, p and 255)
}

/** How much of the pixel is covered by a pure red on white page: 0 (white) to 1 (red). */
fun BufferedImage.redCover(x: Int, y: Int): Double = (255 - rgb(x, y)[1]) / 255.0

/** The sum of red cover along a row from [x0] to [x1], in pixels. */
fun BufferedImage.rowCover(y: Int, x0: Int, x1: Int) = (x0 until x1).sumOf { redCover(it, y) }
fun BufferedImage.colCover(x: Int, y0: Int, y1: Int) = (y0 until y1).sumOf { redCover(x, it) }

/** The number of pixels where the two images differ by more than [tol] in some channel, and the biggest difference. */
fun diff(a: BufferedImage, b: BufferedImage, tol: Int = 2): Pair<Int, Int> {
    var n = 0; var max = 0
    for (y in 0 until minOf(a.height, b.height)) for (x in 0 until minOf(a.width, b.width)) {
        val p = a.rgb(x, y); val q = b.rgb(x, y)
        val d = (0..2).maxOf { Math.abs(p[it] - q[it]) }
        if (d > tol) n++
        max = maxOf(max, d)
    }
    return n to max
}

fun BufferedImage.hexAt(x: Int, y: Int) = hex(getRGB(x, y))

val BB_OUT = File("build/findings/border")

/** Saves [bug] and [expected] side by side, scaled [scale] times with nearest neighbour, as border/[name].png. */
fun saveSideBySide(name: String, bug: BufferedImage, expected: BufferedImage, scale: Int = 8) {
    BB_OUT.mkdirs()
    val gap = 4
    val w = bug.width + expected.width + gap
    val h = maxOf(bug.height, expected.height)
    val out = BufferedImage(w * scale, h * scale, BufferedImage.TYPE_INT_ARGB)
    val g = out.createGraphics()
    g.color = java.awt.Color(0x80, 0x80, 0x80); g.fillRect(0, 0, out.width, out.height)
    g.drawImage(bug, 0, 0, bug.width * scale, bug.height * scale, null)
    g.drawImage(expected, (bug.width + gap) * scale, 0, expected.width * scale, expected.height * scale, null)
    g.dispose()
    ImageIO.write(out, "png", File(BB_OUT, "$name.png"))
}
