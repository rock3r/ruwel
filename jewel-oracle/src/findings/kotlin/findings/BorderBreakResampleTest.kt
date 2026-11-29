// Two follow-up measurements for Jewel's alignment-aware border: Outside on a path at fractional
// densities, and an open path. See BorderBreakTest.kt.
@file:OptIn(androidx.compose.ui.test.ExperimentalTestApi::class)

package findings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.GenericShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.drawscope.Stroke as DrawStroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import java.awt.image.BufferedImage
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.jetbrains.jewel.foundation.Stroke
import org.jetbrains.jewel.foundation.modifier.border as jb

private val Red = Color(0xFFFF0000)
private const val PAGE = 80

private fun onPage(d: Float, mods: Modifier): BufferedImage =
    renderCompose(PAGE, PAGE, d) {
        Box(Modifier.size(PAGE.dp).background(Color.White), contentAlignment = Alignment.Center) {
            Box(Modifier.size(40.dp).then(mods))
        }
    }

/** Exact Outside border: the outline grown by half the width, stroked at the width, on a plain canvas. */
private fun exactOutside(w: Dp, radiusPx: Float): Modifier = Modifier.drawBehind {
    val h = w.toPx() / 2
    drawRoundRect(
        Red, Offset(-h, -h), Size(size.width + 2 * h, size.height + 2 * h),
        CornerRadius(if (radiusPx == 0f) 0f else radiusPx + h), DrawStroke(w.toPx()),
    )
}

private fun roundPath(r: Float) = GenericShape { s, _ -> addRoundRect(RoundRect(0f, 0f, s.width, s.height, r, r)) }
private fun rectPath() = GenericShape { s, _ -> addRect(Rect(0f, 0f, s.width, s.height)) }

class BorderBreakResampleTest {
    /**
     * Outside 3 dp on a path, against an exact reference drawn without an offscreen bitmap. The
     * reference is first checked against Jewel's RectangleShape and RoundedCornerShape, which draw
     * directly, at densities where nothing is resampled.
     */
    @Test
    fun genericOutsideBorderIsSmearedAtFractionalDensity() = evidence("border-break-resample.txt", "Outside on a path, by density") {
        val w = 3.dp
        for (d in listOf(1f, 2f)) {
            val rectRef = diff(onPage(d, exactOutside(w, 0f)), onPage(d, Modifier.jb(Stroke.Alignment.Outside, w, Red, RectangleShape)), 0)
            val rrRef = diff(onPage(d, exactOutside(w, 8f * d)), onPage(d, Modifier.jb(Stroke.Alignment.Outside, w, Red, RoundedCornerShape(8.dp))), 0)
            line("density $d: reference vs RectangleShape ${rectRef}, vs RoundedCornerShape ${rrRef} (differing px, max channel diff)")
            assertEquals(0 to 0, rectRef); assertTrue(rrRef.second <= 2, "reference matches Jewel's rounded border: $rrRef")
        }
        var worst: BufferedImage? = null; var worstRef: BufferedImage? = null; var worstMax = 0
        for (d in listOf(1f, 1.25f, 1.5f, 1.75f, 2f, 3f)) {
            val offset = w.value * d // the bitmap is drawn at pathBounds.left = -w px, so 20 dp * d - w * d from the page's left
            val originPx = 20f * d
            for ((name, shape, r) in listOf(Triple("rect path", rectPath(), 0f), Triple("rounded path", roundPath(8f * d), 8f * d))) {
                val got = onPage(d, Modifier.jb(Stroke.Alignment.Outside, w, Red, shape))
                val ref = onPage(d, exactOutside(w, r))
                val (n, m) = diff(got, ref, 0)
                // where is the largest difference?
                var at = "none"; var mx = 0
                for (y in 0 until got.height) for (x in 0 until got.width) {
                    val a = got.rgb(x, y); val b = ref.rgb(x, y); val dd = (0..2).maxOf { Math.abs(a[it] - b[it]) }
                    if (dd > mx) { mx = dd; at = "($x,$y) got ${got.hexAt(x, y)} exact ${ref.hexAt(x, y)}" }
                }
                line("density $d, $name: $n px differ, max channel diff $m, worst at $at; bitmap origin x = ${"%.3f".format(originPx - offset)} px (fraction ${"%.3f".format((originPx - offset) % 1)})")
                if (name == "rect path") {
                    if (d % 1f == 0f) assertEquals(0, m, "rect path at density $d is exact") else assertTrue(m > 50, "rect path at density $d is smeared: $m")
                }
                if (name == "rect path" && m > worstMax) { worstMax = m; worst = got; worstRef = ref }
            }
        }
        if (worst != null) saveSideBySide("resample", worst, worstRef!!, 6)
    }

    /**
     * An L-shaped open path (down the left side, then along the bottom) as a custom Shape whose
     * Outline.Generic holds a path that is not closed (GenericShape would close it), 4 dp border.
     * Compose's own Inside border is the reference. Pixels: the left edge outside the path line
     * (x 16..20) and inside it (x 20..24), the bottom edge below (y 60..64) and above (y 56..60),
     * and the middle of the missing diagonal.
     */
    @Test
    fun openPathAlignments() = evidence("border-break-open-path.txt", "Open path") {
        val open = object : androidx.compose.ui.graphics.Shape {
            override fun createOutline(size: Size, layoutDirection: androidx.compose.ui.unit.LayoutDirection, density: androidx.compose.ui.unit.Density) =
                androidx.compose.ui.graphics.Outline.Generic(
                    androidx.compose.ui.graphics.Path().apply { moveTo(0f, 0f); lineTo(0f, size.height); lineTo(size.width, size.height) },
                )
        }
        val res = LinkedHashMap<String, BufferedImage>()
        for ((name, al) in listOf("Inside" to Stroke.Alignment.Inside, "Center" to Stroke.Alignment.Center, "Outside" to Stroke.Alignment.Outside)) {
            val img = onPage(1f, Modifier.jb(al, 4.dp, Red, open))
            res[name] = img
            fun band(x0: Int, x1: Int, y0: Int, y1: Int) = (x0 until x1).sumOf { x -> (y0 until y1).sumOf { y -> img.redCover(x, y) } }
            line("$name: ink ${img.inkBounds().show()}; left edge outside=${"%.0f".format(band(16, 20, 30, 50))} inside=${"%.0f".format(band(20, 24, 30, 50))}; " +
                "bottom edge below=${"%.0f".format(band(30, 50, 60, 64))} above=${"%.0f".format(band(30, 50, 56, 60))}; diagonal middle=${"%.1f".format(band(38, 43, 38, 43))}")
        }
        // all three agree: only the L is drawn, on the side the alignment names, and nothing closes it
        assertTrue(res.values.all { img -> (38 until 43).all { x -> (38 until 43).all { y -> img.redCover(x, y) == 0.0 } } })
        saveSideBySide("open-path", res["Outside"]!!, res["Center"]!!, 6)
    }

    private fun BufferedImage.inkBounds() = bounds { (it shr 8 and 255) < 128 }
}
