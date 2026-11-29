// BorderBreak cases run against the no-bitmap prototype (BorderNoBitmapPrototype.kt) next to Jewel's
// modifier, and the cost of both. Red border, blue background, white page; Jewel is `jb`, the prototype `nb`.
@file:OptIn(androidx.compose.ui.test.ExperimentalTestApi::class, org.jetbrains.jewel.foundation.InternalJewelApi::class)

package findings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.CutCornerShape
import androidx.compose.foundation.shape.GenericShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import java.awt.image.BufferedImage
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.jetbrains.jewel.foundation.Stroke
import org.jetbrains.jewel.foundation.modifier.border as jb
import org.jetbrains.jewel.ui.component.gotit.GotItBalloonPosition
import org.jetbrains.jewel.ui.component.gotit.createBalloonOutline

private val Red = Color(0xFFFF0000)
private val Blue = Color(0xFF0000FF)
private val Inside = Stroke.Alignment.Inside
private val Center = Stroke.Alignment.Center
private val Outside = Stroke.Alignment.Outside
private val Alignments = listOf("Inside" to Inside, "Center" to Center, "Outside" to Outside)

private fun rectPath() = GenericShape { s, _ -> addRect(Rect(0f, 0f, s.width, s.height)) }
private fun roundPath(r: Float) = GenericShape { s, _ -> addRoundRect(RoundRect(0f, 0f, s.width, s.height, r, r)) }

private fun centred(page: Int, w: Dp, h: Dp, d: Float, mods: Modifier): BufferedImage =
    renderCompose(page, page, d) {
        Box(Modifier.size(page.dp).background(Color.White), contentAlignment = Alignment.Center) { Box(Modifier.size(w, h).then(mods)) }
    }

private fun BufferedImage.ink() = bounds { (it shr 8 and 255) < 128 }

private fun balloon(arrowHeight: Dp = 8.dp) = object : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline =
        createBalloonOutline(size, layoutDirection, density, 16.dp, arrowHeight, 8.dp, GotItBalloonPosition.BELOW, 24.dp)
}

class BorderBreakPrototypeTest {
    /** Finding 9, the Got It balloon: a border on the outline with its arrow. Row just above the top edge, away from the arrow. */
    @Test
    fun gotItBleed() = evidence("border-proto-gotit.txt", "Got It balloon, Inside border") {
        val c = Color(0xFF27282E)
        for (d in listOf(1f, 2f)) {
            fun img(border: (Modifier) -> Modifier) = renderCompose(220, 100, d) {
                Box(Modifier.size(220.dp, 100.dp).background(Color.White), contentAlignment = Alignment.Center) {
                    Box(Modifier.size(165.dp, 48.dp).then(Modifier.background(c, balloon()).let(border)))
                }
            }
            val x = Math.round((220 - 165) / 2f * d + 120 * d); val y = Math.round((100 - 48) / 2f * d + 8 * d) - 1 // the body starts 8 dp (the arrow height) below the element
            val jewel = img { it.jb(Inside, 1.dp, c, balloon()) }
            val proto = img { it.borderNoBitmap(Inside, 1.dp, c, balloon()) }
            val none = img { it }
            line("density $d, pixel 1 px above the body's top edge, away from the arrow (x=$x, y=$y): no border=${none.hexAt(x, y)} Jewel=${jewel.hexAt(x, y)} prototype=${proto.hexAt(x, y)}")
            assertEquals(none.getRGB(x, y), proto.getRGB(x, y))
            if (d == 2f) saveSideBySide("proto-gotit", jewel, proto, 3)
        }
    }

    /** Bugs 1 to 9 against the prototype. */
    @Test
    fun bugs() = evidence("border-proto-bugs.txt", "Jewel's BorderBreak cases, against the prototype") {
        // 1 expand with a generic outline: draws, and matches the rounded rectangle that Jewel draws
        for ((n, al, e) in listOf(Triple("Center", Center, 1.dp), Triple("Inside", Inside, 1.dp), Triple("Outside", Outside, (-1).dp))) {
            val proto = centred(60, 40.dp, 40.dp, 1f, Modifier.borderNoBitmap(al, 4.dp, Red, roundPath(4f), e))
            val jewel = centred(60, 40.dp, 40.dp, 1f, Modifier.jb(al, 4.dp, Red, RoundedCornerShape(4.dp), e))
            line("1 expand $n $e: prototype draws; vs Jewel's rounded rectangle differing px/max = ${diff(proto, jewel, 0)}")
            assertTrue(diff(proto, jewel, 0).second < 80)
        }
        saveSideBySide("proto-expand", centred(60, 40.dp, 40.dp, 1f, Modifier.borderNoBitmap(Center, 4.dp, Red, roundPath(4f), 1.dp)), centred(60, 40.dp, 40.dp, 1f, Modifier.jb(Center, 4.dp, Red, RoundedCornerShape(4.dp), 1.dp)))
        // 2 alpha
        val half = Red.copy(alpha = 0.5f)
        val p2 = centred(60, 40.dp, 40.dp, 1f, Modifier.borderNoBitmap(Outside, 4.dp, half, rectPath()))
        line("2 alpha 0.5 Outside generic: prototype ${p2.hexAt(8, 30)} (Jewel #FFFFBFBF, exact #FFFF7F7F)")
        assertEquals(0xFFFF7F7F.toInt(), p2.getRGB(8, 30))
        // 3 stale cache
        var w by mutableStateOf(2.dp)
        lateinit var after: BufferedImage
        runSkikoComposeUiTest(size = Size(100f, 100f), density = Density(1f)) {
            setContent { Box(Modifier.size(100.dp).background(Color.White), contentAlignment = Alignment.Center) { Box(Modifier.size(40.dp).borderNoBitmap(Outside, w, Red, roundPath(4f))) } }
            waitForIdle(); w = 20.dp; waitForIdle(); after = onRoot().captureToImage().toAwtImage()
        }
        line("3 width 2 dp -> 20 dp: prototype ink ${after.ink().show()} (Jewel 44 x 44 px, a fresh border 80 x 80)")
        assertEquals(80, after.ink()!!.let { it[2] - it[0] })
        // 4 clamp
        val o4 = centred(100, 20.dp, 20.dp, 1f, Modifier.borderNoBitmap(Outside, 20.dp, Red))
        val c4 = centred(100, 20.dp, 20.dp, 1f, Modifier.borderNoBitmap(Center, 20.dp, Red))
        line("4 clamp: Outside 20 dp on 20 dp ink ${o4.ink().show()} (expected 60 x 60; Jewel 40 x 40); Center ${c4.ink().show()} (expected 40 x 40; Jewel 30 x 30)")
        assertEquals(60, o4.ink()!!.let { it[2] - it[0] }); assertEquals(40, c4.ink()!!.let { it[2] - it[0] })
        // 5 zero-radius corners
        val sq = centred(80, 40.dp, 40.dp, 1f, Modifier.borderNoBitmap(Outside, 8.dp, Red, RoundedCornerShape(0.dp)))
        val ref = centred(80, 40.dp, 40.dp, 1f, Modifier.jb(Outside, 8.dp, Red, RectangleShape))
        val mixed = centred(80, 40.dp, 40.dp, 1f, Modifier.borderNoBitmap(Outside, 8.dp, Red, RoundedCornerShape(0.dp, 12.dp, 12.dp, 12.dp)))
        line("5 RoundedCornerShape(0) Outside 8 dp: pixel (13,13) ${sq.hexAt(13, 13)}; vs RectangleShape ${diff(sq, ref, 0)}; 0 among 12 dp radii (13,13) ${mixed.hexAt(13, 13)}")
        assertEquals(0xFFFF0000.toInt(), sq.getRGB(13, 13)); assertEquals(0xFFFF0000.toInt(), mixed.getRGB(13, 13))
        // 6 expand with zero radii
        for ((n, al) in listOf("Inside" to Inside, "Center" to Center)) {
            val a = centred(80, 40.dp, 40.dp, 1f, Modifier.borderNoBitmap(al, 4.dp, Red, RoundedCornerShape(0.dp), 2.dp))
            val b = centred(80, 40.dp, 40.dp, 1f, Modifier.borderNoBitmap(al, 4.dp, Red, RectangleShape, 2.dp))
            line("6 $n + expand 2 dp, RoundedCornerShape(0) vs RectangleShape: ${diff(a, b, 0)}")
            assertEquals(0 to 0, diff(a, b, 0))
        }
        // 7 fractional width
        val t = Alignments.map { (_, al) -> renderElement(40.dp, 40.dp, 1.5f, Modifier.borderNoBitmap(al, 1.dp, Red)).rowCover(60, 0, 60) }
        line("7 1 dp at density 1.5, row cover left edge: Inside ${"%.2f".format(t[0])}, Center ${"%.2f".format(t[1])}, Outside ${"%.2f".format(t[2])} px (Jewel 2.00 / 1.51 / 1.50)")
        assertTrue(t.all { Math.abs(it - 2.0) < 0.02 })
        // 8 gradient
        val g = Brush.linearGradient(listOf(Red, Blue))
        val gen = centred(100, 60.dp, 60.dp, 1f, Modifier.borderNoBitmap(Outside, 4.dp, g, rectPath()))
        val rect = centred(100, 60.dp, 60.dp, 1f, Modifier.borderNoBitmap(Outside, 4.dp, g, RectangleShape))
        val jrect = centred(100, 60.dp, 60.dp, 1f, Modifier.jb(Outside, 4.dp, g, RoundedCornerShape(0.dp)))
        line("8 gradient: prototype generic vs prototype rectangle ${diff(gen, rect, 0)}; prototype generic vs Jewel's rectangle ${diff(gen, jrect, 8)}; pixel (81,81) ${gen.hexAt(81, 81)}")
        assertTrue(diff(gen, rect, 0).second <= 1)
        // 9 resample across densities, against the exact reference of BorderBreakResampleTest
        for (d in listOf(1f, 1.25f, 1.5f, 1.75f, 2f, 3f)) for ((n, shape, r) in listOf(Triple("rect path", rectPath(), 0f), Triple("rounded path", roundPath(8f * d), 8f * d))) {
            val got = renderCompose(80, 80, d) { Box(Modifier.size(80.dp).background(Color.White), contentAlignment = Alignment.Center) { Box(Modifier.size(40.dp).borderNoBitmap(Outside, 3.dp, Red, shape)) } }
            val exact = renderCompose(80, 80, d) { Box(Modifier.size(80.dp).background(Color.White), contentAlignment = Alignment.Center) { Box(Modifier.size(40.dp).drawBehind {
                val h = kotlin.math.ceil(3.dp.toPx()) / 2
                drawRoundRect(Red, androidx.compose.ui.geometry.Offset(-h, -h), Size(size.width + 2 * h, size.height + 2 * h), androidx.compose.ui.geometry.CornerRadius(if (r == 0f) 0f else r + h), androidx.compose.ui.graphics.drawscope.Stroke(kotlin.math.ceil(3.dp.toPx()))) }) } }
            val (cnt, m) = diff(got, exact, 0)
            line("9 density $d, $n: prototype vs exact (width rounded up, as the prototype does) $cnt px differ, max channel diff $m (Jewel: 0 / 0 for the rect path at 1, 2, 3; up to 111 at 1.25 to 1.75)")
            if (n == "rect path") assertTrue(m <= 2, "prototype rect path at density $d: $m")
        }
    }

    private fun worstAt(a: BufferedImage, b: BufferedImage): String {
        var mx = 0; var at = "none"
        for (y in 0 until a.height) for (x in 0 until a.width) {
            val p = a.rgb(x, y); val q = b.rgb(x, y); val dd = (0..2).maxOf { Math.abs(p[it] - q[it]) }
            if (dd > mx) { mx = dd; at = "($x,$y) ${a.hexAt(x, y)} vs ${b.hexAt(x, y)}" }
        }
        return at
    }

    /** Where Jewel is right: rectangles, rounded rectangles and circles, all alignments, 2 dp, densities 1 and 2. */
    @Test
    fun parityWithJewel() = evidence("border-proto-parity.txt", "Prototype vs Jewel where Jewel is right") {
        val shapes = listOf("rectangle" to RectangleShape, "rounded 6 dp" to RoundedCornerShape(6.dp), "circle" to CircleShape,
            "radii 0/12/4/8" to RoundedCornerShape(0.dp, 12.dp, 4.dp, 8.dp))
        for (d in listOf(1f, 2f)) for ((sn, s) in shapes) for ((an, al) in Alignments) {
            val jewel = centred(80, 40.dp, 40.dp, d, Modifier.background(Blue, s).jb(al, 2.dp, Red, s))
            val proto = centred(80, 40.dp, 40.dp, d, Modifier.background(Blue, s).borderNoBitmap(al, 2.dp, Red, s))
            val (n, m) = diff(jewel, proto, 2)
            line("density $d $sn $an: $n px differ by more than 2, max channel diff $m, worst ${worstAt(jewel, proto)}")
        }
        // the circle against an exact reference: a stroked circle, no background
        for (d in listOf(1f, 2f)) for ((an, al) in Alignments) {
            val off = when (al) { Inside -> -1f; Center -> 0f; else -> 1f } * d // half of 2 dp, in px
            val exact = renderCompose(80, 80, d) { Box(Modifier.size(80.dp).background(Color.White), contentAlignment = Alignment.Center) { Box(Modifier.size(40.dp).drawBehind {
                drawCircle(Red, radius = size.width / 2 + off, style = androidx.compose.ui.graphics.drawscope.Stroke(2.dp.toPx())) }) } }
            val jewel = centred(80, 40.dp, 40.dp, d, Modifier.jb(al, 2.dp, Red, CircleShape))
            val proto = centred(80, 40.dp, 40.dp, d, Modifier.borderNoBitmap(al, 2.dp, Red, CircleShape))
            line("density $d circle $an vs exact stroked circle: Jewel ${diff(jewel, exact, 2)} worst ${worstAt(jewel, exact)}; prototype ${diff(proto, exact, 2)} worst ${worstAt(proto, exact)}")
        }
        // the balloon, Center and Outside (Inside is finding 9) with its own background; Center against a direct stroke
        for (d in listOf(1f, 2f)) for ((an, al) in listOf("Center" to Center, "Outside" to Outside)) {
            fun img(b: Modifier) = renderCompose(220, 100, d) { Box(Modifier.size(220.dp, 100.dp).background(Color.White), contentAlignment = Alignment.Center) { Box(Modifier.size(165.dp, 48.dp).background(Blue, balloon()).then(b)) } }
            val jewel = img(Modifier.jb(al, 1.dp, Red, balloon())); val proto = img(Modifier.borderNoBitmap(al, 1.dp, Red, balloon()))
            val (n, m) = diff(jewel, proto, 2)
            line("density $d balloon $an 1 dp: $n px differ by more than 2, max channel diff $m, worst ${worstAt(jewel, proto)}")
        }
    }

    /**
     * Sharp spikes: the balloon's arrow tip. Jewel's offscreen bitmap is the path bounds inflated by the
     * border's outer offset, but a miter extends up to 2.24 times (here) that offset past the tip, so the
     * tip is cut off at the bitmap. Reference: the same stroke and clip on the canvas, no bitmap.
     */
    @Test
    fun spikeTipIsCutByTheBitmap() = evidence("border-break-spike.txt", "Spike tip") {
        val sh = balloon()
        for (d in listOf(1f, 2f, 3f)) {
            fun page(b: Modifier) = renderCompose(120, 100, d) { Box(Modifier.size(120.dp, 100.dp).background(Color.White), contentAlignment = Alignment.Center) { Box(Modifier.size(80.dp, 48.dp).then(b)) } }
            val exactOutside = page(Modifier.drawBehind {
                val o = sh.createOutline(size, LayoutDirection.Ltr, this) as Outline.Generic
                clipPath(o.path, androidx.compose.ui.graphics.ClipOp.Difference) { drawPath(o.path, Red, style = androidx.compose.ui.graphics.drawscope.Stroke(2 * 4.dp.toPx(), miter = 4f)) }
            })
            val jewel = page(Modifier.jb(Outside, 4.dp, Red, sh))
            val proto = page(Modifier.borderNoBitmap(Outside, 4.dp, Red, sh))
            fun top(i: BufferedImage) = i.ink()!![1]
            line("density $d Outside 4 dp: topmost ink row of the arrow tip: exact ${top(exactOutside)}, Jewel ${top(jewel)}, prototype ${top(proto)} (element top at row ${Math.round(26 * d)}); differing px vs exact: Jewel ${diff(jewel, exactOutside, 2)}, prototype ${diff(proto, exactOutside, 2)}")
            if (d == 2f) { saveSideBySide("spike-tip", jewel, exactOutside, 3) }
        }
    }

    /** Mixed radii (0, 12, 4, 8 dp), 2 dp border, no background, against the exact ring: outer rounded rectangle minus the inner one. */
    @Test
    fun mixedRadiiAgainstExactRing() = evidence("border-break-mixed-radii.txt", "Mixed radii vs exact ring") {
        val sh = RoundedCornerShape(0.dp, 12.dp, 4.dp, 8.dp)
        for (d in listOf(1f, 2f)) for ((an, al) in Alignments) {
            val exact = centred(80, 40.dp, 40.dp, d, Modifier.drawBehind {
                val w = 2.dp.toPx(); val rr = (sh.createOutline(size, LayoutDirection.Ltr, this) as Outline.Rounded).roundRect
                fun grow(dl: Float): RoundRect {
                    fun c(r: androidx.compose.ui.geometry.CornerRadius) = if (r.x == 0f) androidx.compose.ui.geometry.CornerRadius.Zero else androidx.compose.ui.geometry.CornerRadius(maxOf(0f, r.x + dl))
                    return RoundRect(rr.left - dl, rr.top - dl, rr.right + dl, rr.bottom + dl, c(rr.topLeftCornerRadius), c(rr.topRightCornerRadius), c(rr.bottomRightCornerRadius), c(rr.bottomLeftCornerRadius))
                }
                val (outer, inner) = when (al) { Inside -> 0f to -w; Center -> w / 2 to -w / 2; else -> w to 0f }
                drawPath(androidx.compose.ui.graphics.Path().apply { fillType = androidx.compose.ui.graphics.PathFillType.EvenOdd; addRoundRect(grow(outer)); addRoundRect(grow(inner)) }, Red)
            })
            val jewel = centred(80, 40.dp, 40.dp, d, Modifier.jb(al, 2.dp, Red, sh))
            val proto = centred(80, 40.dp, 40.dp, d, Modifier.borderNoBitmap(al, 2.dp, Red, sh))
            line("density $d $an: Jewel vs exact ${diff(jewel, exact, 2)} worst ${worstAt(jewel, exact)}; prototype vs exact ${diff(proto, exact, 2)} worst ${worstAt(proto, exact)}")
            if (d == 2f && an == "Inside") saveSideBySide("mixed-radii-inside", jewel, exact, 3)
        }
    }

    /** Rough cost: renders of a generic-outline border, headless; variants interleaved in rounds so drift hits them equally. */
    @Test
    fun cost() = evidence("border-proto-cost.txt", "Cost, generic outline") {
        val shape = roundPath(24f)
        class Variant(val label: String, val vary: Boolean, val mod: (Dp) -> Modifier) { val times = ArrayList<Long>() }
        val variants = listOf(
            Variant("no border (baseline), repaint", false) { Modifier },
            Variant("Jewel, repaint only", false) { Modifier.jb(Outside, it, Red, shape) },
            Variant("prototype, repaint only", false) { Modifier.borderNoBitmap(Outside, it, Red, shape) },
            Variant("no border (baseline), width changes", true) { Modifier },
            Variant("Jewel, width changes every render", true) { Modifier.jb(Outside, it, Red, shape) },
            Variant("prototype, width changes every render", true) { Modifier.borderNoBitmap(Outside, it, Red, shape) },
        )
        repeat(5) { round ->
            for (v in variants) {
                var tick by mutableStateOf(0)
                runSkikoComposeUiTest(size = Size(120f, 120f), density = Density(2f)) {
                    setContent {
                        Box(Modifier.size(120.dp).background(Color.White).drawBehind { tick }, contentAlignment = Alignment.Center) {
                            Box(Modifier.size(80.dp).then(v.mod(if (v.vary && tick % 2 == 1) 3.dp else 2.dp)))
                        }
                    }
                    waitForIdle()
                    repeat(400) { i ->
                        tick++
                        val t0 = System.nanoTime()
                        waitForIdle(); onRoot().captureToImage()
                        if (i >= 100 && !(round == 0)) v.times += System.nanoTime() - t0 // round 0 is a warm-up
                    }
                }
            }
        }
        val med = variants.associate { v -> v.label to v.times.sorted()[v.times.size / 2] / 1000.0 }
        for (v in variants) line("${v.label}: median ${"%.1f".format(med[v.label])} us per render (${v.times.size} renders; 120 x 120 dp page at density 2, captureToImage included)")
        val b1 = med["no border (baseline), repaint"]!!; val b2 = med["no border (baseline), width changes"]!!
        line("border cost without the baseline: Jewel repaint ${"%.1f".format(med["Jewel, repaint only"]!! - b1)} us, prototype repaint ${"%.1f".format(med["prototype, repaint only"]!! - b1)} us; " +
            "Jewel width change ${"%.1f".format(med["Jewel, width changes every render"]!! - b2)} us, prototype width change ${"%.1f".format(med["prototype, width changes every render"]!! - b2)} us")
    }
}
