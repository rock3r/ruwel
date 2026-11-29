// Prototype: Jewel's alignment-aware border without the offscreen bitmap.
//
// The border is the region between two offset copies of the outline:
//   outer edge at offset `a`, inner edge at offset `b` (a > b), positive = away from the shape.
//   Inside: a = e, b = e - w      Center: a = e + w/2, b = e - w/2      Outside: a = e + w, b = e
//   (e = expand, w = width in pixels)
// offsetRegion(P, t) is P for t = 0, P united with a stroke of P at width 2t for t > 0, and P minus
// a stroke of P at width 2|t| for t < 0. The stroke outline comes from Skia (PathUtils.fillPathWithPaint) with
// the same Miter join, miter limit 4 and Butt caps Jewel's strokes use. The border is one path,
// Difference(offsetRegion(a), offsetRegion(b)). That is what is built when `expand` is set. Without
// `expand` the same border is one stroke (see the comment in the code). Both are cached with
// drawWithCache; no bitmap, no TODO, no brush sized to anything but the element.
//
// Width rule, the same for all three alignments: Dp.Hairline, 0 and anything under 1 px give 1 px;
// otherwise the width in pixels rounded up (Compose's own rule). There is no clamp to half the size:
// an Inside border wider than that fills the shape, as the geometry says.
// Kept: a clip plus one stroke when there is no `expand`; Path.op only for `expand`. Path.op everywhere
// was tried first and was less accurate on curves (BorderBreakPrototypeTest.parityWithJewel).
package findings

import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.ClipOp
import androidx.compose.ui.graphics.drawscope.Stroke as DrawStroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.PathOperation
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asComposePath
import androidx.compose.ui.graphics.asSkiaPath
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.isUnspecified
import kotlin.math.ceil
import org.jetbrains.jewel.foundation.Stroke
import org.jetbrains.skia.Paint
import org.jetbrains.skia.PaintMode
import org.jetbrains.skia.PaintStrokeJoin
import org.jetbrains.skia.PathUtils

fun Modifier.borderNoBitmap(
    alignment: Stroke.Alignment, width: Dp, color: Color, shape: Shape = RectangleShape, expand: Dp = Dp.Unspecified,
): Modifier = borderNoBitmap(alignment, width, SolidColor(color), shape, expand)

fun Modifier.borderNoBitmap(
    alignment: Stroke.Alignment, width: Dp, brush: Brush, shape: Shape = RectangleShape, expand: Dp = Dp.Unspecified,
): Modifier = drawWithCache {
    val w = if (width == Dp.Hairline || width.toPx() < 1f) 1f else ceil(width.toPx())
    val e = if (expand.isUnspecified) 0f else expand.toPx()
    val (a, b) = when (alignment) {
        Stroke.Alignment.Inside -> e to e - w
        Stroke.Alignment.Center -> e + w / 2 to e - w / 2
        Stroke.Alignment.Outside -> e + w to e
    }
    val outline = shape.createOutline(size, layoutDirection, this)
    val base = Path().apply {
        when (outline) {
            is Outline.Rectangle -> addRect(outline.rect)
            is Outline.Rounded -> addRoundRect(outline.roundRect)
            is Outline.Generic -> addPath(outline.path)
        }
    }
    // Without `expand`, one stroke is enough, and Skia's own stroker is exact (Path.op on a stroke outline
    // was off by up to 25 % on the edge pixels of a circle, measured): Inside strokes at 2w inside a clip of
    // the shape, Outside at 2w outside it, Center at w. The clip does not antialias twice: the stroke covers
    // the clip's edge pixels completely, so only the clip's coverage shows. With `expand` the border is a
    // band between two offset outlines, which a stroke and a clip cannot make, so it is one Path.op result.
    // Rectangles and rounded rectangles: the border is the outer rounded rectangle (offset a) minus the inner
    // one (offset b), one even-odd fill. Zero radii stay zero, no radius goes below zero, so a square corner
    // stays square and a radius smaller than the width gives a sharp inner corner and a round outer one.
    // When all four corners are round (a circle, a pill) and Inside's radii are larger than w/2, one stroke of
    // the centre line is used instead, as Jewel does: a fill of two circles was off by up to 113/255 on edge
    // pixels, a stroke of the centre line was off by up to 70/255 with a zero-radius corner at density 2
    // (BorderBreakPrototypeTest.parityWithJewel, mixedRadiiAgainstExactRing).
    val centre: RoundRect? = when (outline) {
        is Outline.Rounded -> outline.roundRect
        is Outline.Rectangle -> RoundRect(outline.rect)
        is Outline.Generic -> null
    }
    var centreLine = false
    val centreStroke: Path? = centre?.let { rr ->
        fun grow(dl: Float): RoundRect {
            fun c(r: CornerRadius) = if (r.x == 0f || r.y == 0f) CornerRadius.Zero else CornerRadius(maxOf(0f, r.x + dl), maxOf(0f, r.y + dl))
            return RoundRect(rr.left - dl, rr.top - dl, rr.right + dl, rr.bottom + dl, c(rr.topLeftCornerRadius), c(rr.topRightCornerRadius), c(rr.bottomRightCornerRadius), c(rr.bottomLeftCornerRadius))
        }
        val outer = grow(a); val inner = grow(b)
        val radii = listOf(rr.topLeftCornerRadius, rr.topRightCornerRadius, rr.bottomRightCornerRadius, rr.bottomLeftCornerRadius)
        val allRound = radii.all { it.x > 0f && it.y > 0f }
        val small = alignment == Stroke.Alignment.Inside && radii.any { it.x <= w / 2 || it.y <= w / 2 }
        val c = grow(a + (b - a) / 2)
        if (allRound && !small && c.width > 0f && c.height > 0f) { centreLine = true; return@let Path().apply { addRoundRect(c) } }
        Path().apply {
            fillType = PathFillType.EvenOdd
            addRoundRect(outer)
            if (inner.width > 0f && inner.height > 0f) addRoundRect(inner)
        }
    }
    val border = if (centreStroke != null || e == 0f || a == b) null else Path().apply { op(offsetRegion(base, a), offsetRegion(base, b), PathOperation.Difference) }
    onDrawWithContent {
        drawContent()
        when {
            centreStroke != null && centreLine -> drawPath(centreStroke, brush, style = DrawStroke(w, miter = 4f))
            centreStroke != null -> drawPath(centreStroke, brush)
            border != null -> drawPath(border, brush)
            alignment == Stroke.Alignment.Center -> drawPath(base, brush, style = DrawStroke(w, miter = 4f))
            alignment == Stroke.Alignment.Inside -> clipPath(base, ClipOp.Intersect) { drawPath(base, brush, style = DrawStroke(2 * w, miter = 4f)) }
            else -> clipPath(base, ClipOp.Difference) { drawPath(base, brush, style = DrawStroke(2 * w, miter = 4f)) }
        }
    }
}

private fun strokeOf(path: Path, width: Float): Path {
    val paint = Paint().apply {
        mode = PaintMode.STROKE
        strokeWidth = width
        strokeJoin = PaintStrokeJoin.MITER
        strokeMiter = 4f
    }
    return PathUtils.fillPathWithPaint(path.asSkiaPath(), paint)!!.asComposePath()
}

private fun offsetRegion(base: Path, t: Float): Path = when {
    t == 0f -> base
    t > 0f -> Path().apply { op(base, strokeOf(base, 2 * t), PathOperation.Union) }
    else -> Path().apply { op(base, strokeOf(base, -2 * t), PathOperation.Difference) }
}
