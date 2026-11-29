// Measured breakages of Jewel's alignment-aware border modifier (Modifier.border(Stroke.Alignment, ...),
// BorderWithAlignmentNode in jewel-foundation). Each test renders headless with Skia's software
// rasteriser, measures pixels, and saves a "bug | expected" PNG to BB_OUT. Red border, blue background,
// white page. Inside without `expand` delegates to Compose's own border, so the bugs are in Center,
// Outside, and Inside with `expand`.
@file:OptIn(androidx.compose.ui.test.ExperimentalTestApi::class)

package findings

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.GenericShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import java.awt.image.BufferedImage
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.jetbrains.jewel.foundation.Stroke
import org.jetbrains.jewel.foundation.modifier.border as jb

private val Red = Color(0xFFFF0000)
private val Blue = Color(0xFF0000FF)
private val Inside = Stroke.Alignment.Inside
private val Center = Stroke.Alignment.Center
private val Outside = Stroke.Alignment.Outside

private fun rectPath() = GenericShape { s, _ -> addRect(Rect(0f, 0f, s.width, s.height)) }
private fun roundPath(r: Float) = GenericShape { s, _ -> addRoundRect(RoundRect(0f, 0f, s.width, s.height, r, r)) }

/** [mods] on a [w] x [h] dp element centred on a white [page] x [page] dp page. */
private fun centred(page: Int, w: Dp, h: Dp, d: Float, mods: Modifier): BufferedImage =
    renderCompose(page, page, d) {
        Box(Modifier.size(page.dp).background(Color.White), contentAlignment = Alignment.Center) {
            Box(Modifier.size(w, h).then(mods))
        }
    }

private fun BufferedImage.inkBounds() = bounds { (it shr 8 and 255) < 128 }

class BorderBreakTest {
    /**
     * With `expand` set, a border on a generic outline (a `GenericShape`, a cut corner, the balloon)
     * throws NotImplementedError ("Not implemented for generic border") unless it is Outside with a
     * positive expand: Center and Inside with a positive expand below the width, and Outside with a
     * negative expand. The composition dies. Rounded rectangles draw the same call.
     */
    @Test
    fun genericBorderWithExpandThrowsNotImplemented() = evidence("border-break-expand-crash.txt", "Generic border with expand") {
        fun attempt(al: Stroke.Alignment, expand: Dp) =
            runCatching { centred(60, 40.dp, 40.dp, 1f, Modifier.jb(al, 4.dp, Red, roundPath(4f), expand)) }.exceptionOrNull()
        val cases = listOf(Triple("Center", Center, 1.dp), Triple("Inside", Inside, 1.dp), Triple("Outside", Outside, (-1).dp))
        for ((name, al, e) in cases) {
            val t = attempt(al, e)
            line("generic $name expand=$e: ${t?.let { it::class.simpleName + ": " + it.message } ?: "drew"}")
            assertTrue(t is NotImplementedError || t?.cause is NotImplementedError || t?.toString()?.contains("Not implemented") == true, "$name should throw")
            val ok = runCatching {
                centred(60, 40.dp, 40.dp, 1f, Modifier.jb(al, 4.dp, Red, RoundedCornerShape(4.dp), e))
            }
            line("rounded $name expand=$e: ${if (ok.isSuccess) "drew" else ok.exceptionOrNull().toString()}")
            assertTrue(ok.isSuccess)
        }
        line("generic Outside expand=+1dp: ${attempt(Outside, 1.dp) ?: "drew"}")
        assertEquals(null, attempt(Outside, 1.dp))
        val expected = centred(60, 40.dp, 40.dp, 1f, Modifier.jb(Center, 4.dp, Red, RoundedCornerShape(4.dp), 1.dp))
        val blank = BufferedImage(60, 60, BufferedImage.TYPE_INT_ARGB).also { g -> g.createGraphics().apply { color = java.awt.Color.WHITE; fillRect(0, 0, 60, 60); dispose() } }
        saveSideBySide("expand-crash", blank, expected)
    }

    /**
     * A semi-transparent solid colour on an Outside border of a generic outline is drawn at the square
     * of its alpha: the offscreen mask is Alpha8 and already holds the colour's alpha, and the tint
     * multiplies by it again.
     */
    @Test
    fun semiTransparentGenericOutsideBorderIsAlphaSquared() = evidence("border-break-alpha.txt", "Alpha squared") {
        val half = Red.copy(alpha = 0.5f)
        val generic = centred(60, 40.dp, 40.dp, 1f, Modifier.jb(Outside, 4.dp, half, rectPath()))
        val rect = centred(60, 40.dp, 40.dp, 1f, Modifier.jb(Outside, 4.dp, half, RectangleShape))
        // 50 % red on white is (255, 128, 128); 25 % is (255, 191, 191)
        line("Outside 4 dp, red at alpha 0.5, left of the element: generic=${generic.hexAt(8, 30)} rectangle=${rect.hexAt(8, 30)}")
        assertEquals(0xFFFF7F7F.toInt(), rect.getRGB(8, 30))
        assertEquals(0xFFFFBFBF.toInt(), generic.getRGB(8, 30))
        for (a in listOf(0.2f, 0.8f)) {
            val g = centred(60, 40.dp, 40.dp, 1f, Modifier.jb(Outside, 4.dp, Red.copy(alpha = a), rectPath())).redCover(8, 30)
            line("alpha $a: generic cover=${"%.3f".format(g)} (expected $a, a squared ${a * a})")
            assertTrue(Math.abs(g - a * a) < 0.02)
        }
        saveSideBySide("alpha-squared", generic, rect)
    }

    /**
     * The offscreen bitmap is reused when `size` fits it, but its size comes from the path bounds
     * plus the border, not from `size`. A wider Outside border on the same element draws into a
     * bitmap that is too small, and the border is cut off.
     */
    @Test
    fun widerOutsideBorderOnGenericIsCutByStaleBitmap() = evidence("border-break-stale-cache.txt", "Stale offscreen bitmap") {
        var w by mutableStateOf(2.dp)
        lateinit var before: BufferedImage
        lateinit var after: BufferedImage
        runSkikoComposeUiTest(size = Size(100f, 100f), density = Density(1f)) {
            setContent {
                Box(Modifier.size(100.dp).background(Color.White), contentAlignment = Alignment.Center) {
                    Box(Modifier.size(40.dp).jb(Outside, w, Red, roundPath(4f)))
                }
            }
            waitForIdle(); before = onRoot().captureToImage().toAwtImage()
            w = 20.dp; waitForIdle(); after = onRoot().captureToImage().toAwtImage()
        }
        val fresh = centred(100, 40.dp, 40.dp, 1f, Modifier.jb(Outside, 20.dp, Red, roundPath(4f)))
        line("ink after 2 dp -> 20 dp: ${after.inkBounds().show()}; a fresh 20 dp border: ${fresh.inkBounds().show()}")
        val f = fresh.inkBounds()!!; val a = after.inkBounds()!!
        assertEquals(80, f[2] - f[0]) // 40 dp element + 20 dp on each side
        assertTrue(a[2] - a[0] < 80, "after the change the border is cut: ${a[2] - a[0]} px wide")
        saveSideBySide("stale-cache", after, fresh)
    }

    /**
     * `strokeWidthPx` is clamped to half the element's smaller side for every alignment. For Inside
     * that is right. For Outside and Center the border does not need the room, but it is cut anyway:
     * a 20 dp Outside border on a 20 dp element draws 10 dp out, not 20.
     */
    @Test
    fun outsideAndCenterWidthIsClampedToHalfTheElement() = evidence("border-break-width-clamp.txt", "Width clamp") {
        val outside = centred(100, 20.dp, 20.dp, 1f, Modifier.jb(Outside, 20.dp, Red))
        val outsideRef = centred(100, 60.dp, 60.dp, 1f, Modifier.border(20.dp, Red, RectangleShape))
        val center = centred(100, 20.dp, 20.dp, 1f, Modifier.jb(Center, 20.dp, Red))
        val centerRef = centred(100, 40.dp, 40.dp, 1f, Modifier.border(20.dp, Red, RectangleShape))
        line("Outside 20 dp on 20 dp: ink ${outside.inkBounds().show()}; expected ${outsideRef.inkBounds().show()}")
        line("Center 20 dp on 20 dp: ink ${center.inkBounds().show()}; expected ${centerRef.inkBounds().show()}")
        assertEquals(40, outside.inkBounds()!!.let { it[2] - it[0] })
        assertEquals(60, outsideRef.inkBounds()!!.let { it[2] - it[0] })
        assertEquals(30, center.inkBounds()!!.let { it[2] - it[0] })
        assertEquals(40, centerRef.inkBounds()!!.let { it[2] - it[0] })
        saveSideBySide("width-clamp", outside, outsideRef)
    }

    /**
     * Outside grows every corner radius by half the width, also a radius of 0. A square corner
     * (RoundedCornerShape(0.dp), or one 0 among other radii) gets a rounded outer corner of radius
     * `width`, where Outside of a rectangle has a square one. Inside and Center with `expand` also
     * differ from the rectangle: a zero radius shrinks to a negative one.
     */
    @Test
    fun zeroRadiusCornerIsRoundedOnOutside() = evidence("border-break-zero-radius.txt", "Zero radius corners") {
        val sq = centred(80, 40.dp, 40.dp, 1f, Modifier.jb(Outside, 8.dp, Red, RoundedCornerShape(0.dp)))
        val ref = centred(80, 40.dp, 40.dp, 1f, Modifier.jb(Outside, 8.dp, Red, RectangleShape))
        // element at 20..60; the outer corner of the border is at (12, 12); (13, 13) is 1 px inside it
        line("RoundedCornerShape(0) Outside 8 dp, pixel (13,13): ${sq.hexAt(13, 13)}; RectangleShape: ${ref.hexAt(13, 13)}; differing pixels ${diff(sq, ref)}")
        assertEquals(0xFFFF0000.toInt(), ref.getRGB(13, 13))
        assertEquals(0xFFFFFFFF.toInt(), sq.getRGB(13, 13))
        val mixed = centred(80, 40.dp, 40.dp, 1f, Modifier.jb(Outside, 8.dp, Red, RoundedCornerShape(0.dp, 12.dp, 12.dp, 12.dp)))
        line("0 among 12 dp radii, top-left corner pixel (13,13): ${mixed.hexAt(13, 13)}")
        assertEquals(0xFFFFFFFF.toInt(), mixed.getRGB(13, 13))
        for (al in listOf(Inside, Center)) {
            val a = centred(80, 40.dp, 40.dp, 1f, Modifier.jb(al, 4.dp, Red, RoundedCornerShape(0.dp), 2.dp))
            val b = centred(80, 40.dp, 40.dp, 1f, Modifier.jb(al, 4.dp, Red, RectangleShape, 2.dp))
            val (n, m) = diff(a, b)
            line("$al + expand 2 dp: RoundedCornerShape(0) vs RectangleShape differ in $n px, up to $m")
            assertTrue(n > 0)
        }
        saveSideBySide("zero-radius-outside", sq, ref)
    }

    /**
     * Inside goes to Compose's border, which rounds the width up to whole pixels; Center and
     * Outside use the width as it is. At density 1.5 a 1 dp border is 2 px Inside and 1.5 px otherwise,
     * so the same `width` draws a different thickness for each alignment.
     */
    @Test
    fun fractionalWidthDiffersBetweenInsideAndOtherAlignments() = evidence("border-break-fractional-width.txt", "Fractional width") {
        val o = 30 // 20 dp x 1.5: the element starts at x = 30 px
        fun thick(al: Stroke.Alignment, s: androidx.compose.ui.graphics.Shape): Double =
            renderElement(40.dp, 40.dp, 1.5f, Modifier.jb(al, 1.dp, Red, s)).rowCover(o + 30, 0, o + 30)
        for (s in listOf("rectangle" to RectangleShape, "rounded 6 dp" to RoundedCornerShape(6.dp))) {
            val t = listOf(Inside, Center, Outside).map { thick(it, s.second) }
            line("1 dp at density 1.5, ${s.first}: Inside=${"%.2f".format(t[0])} px, Center=${"%.2f".format(t[1])} px, Outside=${"%.2f".format(t[2])} px")
            assertEquals(2.0, t[0], 0.02)
            assertEquals(1.5, t[1], 0.05)
            assertEquals(1.5, t[2], 0.05)
        }
        saveSideBySide(
            "fractional-width",
            renderElement(40.dp, 40.dp, 1.5f, Modifier.jb(Inside, 1.dp, Red)),
            renderElement(40.dp, 40.dp, 1.5f, Modifier.jb(Outside, 1.dp, Red)),
        )
    }

    /**
     * The same gradient on the same shape gives different pixels when the outline is a path: the
     * offscreen bitmap is the path bounds plus the border, and the brush is sized to the bitmap, not
     * to the element.
     */
    @Test
    fun gradientOnGenericOutlineIsSizedToTheBitmap() = evidence("border-break-gradient.txt", "Gradient size") {
        val g = Brush.linearGradient(listOf(Red, Blue))
        val gen = centred(100, 60.dp, 60.dp, 1f, Modifier.jb(Outside, 4.dp, g, rectPath()))
        val rect = centred(100, 60.dp, 60.dp, 1f, Modifier.jb(Outside, 4.dp, g, RoundedCornerShape(0.dp)))
        line("bottom-right corner pixel (76+... ) generic=${gen.hexAt(81, 81)} rectangle=${rect.hexAt(81, 81)}; differing ${diff(gen, rect)}")
        val (n, m) = diff(gen, rect, 8)
        assertTrue(n > 100 && m > 20, "gradient differs in $n px, up to $m")
        saveSideBySide("gradient-bitmap-size", gen, rect)
    }
}
