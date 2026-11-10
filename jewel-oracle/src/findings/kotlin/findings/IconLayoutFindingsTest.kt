// Findings on the new icon API's layer layout, all drawn by Jewel's own `Icon` (the platform's
// layer renderers from icons-impl 263.7307.200, painted through Jewel's ComposeLayerPaintingContext):
// "fill area shrinks the icon instead of filling the area", "a scaled row or column moves its
// children by their unscaled size", "a shape's scale modifier changes its space but not its size"
// and "an image ignores its cutout margin". The test images are solid squares, so the ink of each
// colour is exactly the area a layer painted. Density 1, so 1 dp is 1 px.
package findings

import com.intellij.platform.icons.design.dp
import com.intellij.platform.icons.design.circle
import com.intellij.platform.icons.design.rectangle
import com.intellij.platform.icons.design.sRGB
import com.intellij.platform.icons.design.IconAlign
import com.intellij.platform.icons.modifiers.IconModifier
import com.intellij.platform.icons.modifiers.align
import com.intellij.platform.icons.modifiers.cutoutMargin
import com.intellij.platform.icons.modifiers.scale
import com.intellij.platform.icons.scale.factor
import com.intellij.platform.icons.scale.fillArea
import com.intellij.platform.icons.scale.fitArea
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class IconLayoutFindingsTest {
    @Test
    fun fillAreaShrinksTheIcon() = evidence("18-fill-area.txt", "Finding: icon layout, fill area shrinks the icon instead of filling the area") {
        line("Scale factors from the platform's own IconScale.toFactor (DefaultFillAreaScale / DefaultFitAreaScale),")
        line("for a 32 x 32 px source (a 16 dp icon at density 2) and a 24 x 20 dp area (48 x 40 px):")
        val fill = fillArea(24.dp, 20.dp).toFactor(2f, 32, 32, 1f)
        val fit = fitArea(24.dp, 20.dp).toFactor(2f, 32, 32, 1f)
        line("  fillArea(24.dp, 20.dp) -> $fill   (covering the area needs max(48/32, 40/32) = 1.5)")
        line("  fitArea(24.dp, 20.dp)  -> $fit   (fitting it needs min(48/32, 40/32) = 1.25)")
        val rectFill = fillArea(24.dp, 20.dp).toFactor(2f, 32, 16, 1f)
        line("  fillArea(24.dp, 20.dp) on a 32 x 16 px source -> $rectFill   (covering needs max(48/32, 40/16) = 2.5)")
        val smaller = fillArea(8.dp, 4.dp).toFactor(2f, 32, 32, 1f)
        line("  fillArea(8.dp, 4.dp) on a 32 x 32 px source -> $smaller   (covering needs max(16/32, 8/32) = 0.5)")
        line()
        line("Drawn by Jewel's Icon at density 2 in a 32 dp box: a solid red 16 x 16 dp square, then a solid red 16 x 8 dp bar,")
        line("each with IconModifier.scale(fillArea(24.dp, 20.dp)). The red ink is exactly the drawn image:")
        val square = jewelIcon(32, density = 2f) { image("findings/red16.svg", loader, IconModifier.scale(fillArea(24.dp, 20.dp))) }
        val bar = jewelIcon(32, density = 2f) { image("findings/red16x8.svg", loader, IconModifier.scale(fillArea(24.dp, 20.dp))) }
        val sq = square.bounds(::isRed)
        val br = bar.bounds(::isRed)
        line("  square: ${sq.show()}   (a covering image is at least 48 x 40 px)")
        line("  bar:    ${br.show()}   (a covering image is at least 48 x 40 px)")
        line()
        assertEquals(0.8f, fill, 1e-4f)
        assertEquals(32f / 48f, rectFill, 1e-4f)
        assertEquals(4f, smaller, 1e-4f)
        assertContentEquals(intArrayOf(0, 0, 26, 26), sq, "fillArea draws the 32 px square at 26 px, the factor 0.8 rounded")
        assertContentEquals(intArrayOf(0, 0, 21, 11), br, "fillArea draws the 32 x 16 px bar at 21 x 11 px, the factor 0.67 rounded")
        line("Result: the factor is max(source/area) rather than max(area/source). Drawn, the 16 x 16 dp square shrinks to")
        line("26 x 26 px (factor 0.8) instead of covering 48 x 40 px, and the 16 x 8 dp bar to 21 x 11 px (factor 0.67 instead")
        line("of 2.5). From toFactor alone (not drawn): for the 16 x 16 dp square, fillArea(8.dp, 4.dp), an area smaller than")
        line("the icon, gives the factor 4 instead of 0.5, so it enlarges the icon instead of halving it. Reproduced.")
    }

    @Test
    fun aScaledRowOrColumnMovesItsChildrenByTheirUnscaledSize() =
        evidence("20-scaled-layout.txt", "Finding: icon layers, a scaled row or column moves its children by their unscaled size") {
            line("A row and a column at IconModifier.scale(factor(0.5f)) with two 16 x 16 dp children, red then blue, in a 32 dp box.")
            line("At half scale each child is 8 x 8 px and the row reserves 16 x 8 px (the column 8 x 16 px). Laid out by its scaled")
            line("size, the blue child starts at 8 px; by its unscaled size, at 16 px, outside what the icon reserves.")
            val half = IconModifier.scale(factor(0.5f))
            val row = jewelIcon(32) { row(half) { image("findings/red16.svg", loader); image("findings/blue16.svg", loader) } }
            val column = jewelIcon(32) { column(half) { image("findings/red16.svg", loader); image("findings/blue16.svg", loader) } }
            line("  row:    red ${row.bounds(::isRed).show()}, blue ${row.bounds(::isBlue).show()}")
            line("  column: red ${column.bounds(::isRed).show()}, blue ${column.bounds(::isBlue).show()}")
            line()
            line("The same row with a third, green child, to show where the next offset falls:")
            val three = jewelIcon(48) {
                row(half) { image("findings/red16.svg", loader); image("findings/blue16.svg", loader); image("findings/green16.svg", loader) }
            }
            line("  red ${three.bounds(::isRed).show()}, blue ${three.bounds(::isBlue).show()}, green ${three.bounds(::isGreen).show()}")
            line()
            assertContentEquals(intArrayOf(0, 0, 8, 8), row.bounds(::isRed))
            assertEquals(null, row.bounds(::isBlue), "the row's second child is not drawn")
            assertEquals(null, column.bounds(::isBlue), "the column's second child is not drawn")
            assertContentEquals(intArrayOf(16, 0, 24, 8), three.bounds(::isBlue), "the second child starts at the first one's unscaled width")
            assertEquals(null, three.bounds(::isGreen), "the third child is not drawn")
            line("Result: each child is drawn at half size, but the next one starts after the previous child's unscaled size")
            line("(16 px, not 8 px). The Icon node is as large as the icon's reserved size and Jewel paints it in a save layer")
            line("of that size, so whatever lands past it is cut off: with two children the second is not drawn at all, in a")
            line("row and in a column, and with three the third is not. Reproduced.")
        }

    @Test
    fun aShapeScaleChangesItsSpaceButNotItsSize() =
        evidence("21-shape-scale.txt", "Finding: icon shapes, a shape's scale modifier changes its space but not its size") {
            line("A row: a red 4 x 4 dp rectangle shape with its own IconModifier.scale(factor(2f)), then a solid blue 8 x 8 dp image.")
            line("The red ink is the painted shape; where blue starts is the space the shape takes.")
            val scaled = jewelIcon(32) {
                row {
                    shape(sRGB("#FF0000"), rectangle(4.dp, 4.dp), IconModifier.scale(factor(2f)))
                    image("findings/blue8.svg", loader)
                }
            }
            val plain = jewelIcon(32) {
                row {
                    shape(sRGB("#FF0000"), rectangle(4.dp, 4.dp))
                    image("findings/blue8.svg", loader)
                }
            }
            val circle = jewelIcon(32) {
                row {
                    shape(sRGB("#FF0000"), circle(2.dp), IconModifier.scale(factor(2f)))
                    image("findings/blue8.svg", loader)
                }
            }
            line("  with scale(factor(2f)): red ${scaled.bounds(::isRed).show()}, blue ${scaled.bounds(::isBlue).show()}")
            line("  a circle of radius 2 dp with scale(factor(2f)): red ${circle.bounds(::isRed).show()}, blue ${circle.bounds(::isBlue).show()}")
            line("  without a scale:        red ${plain.bounds(::isRed).show()}, blue ${plain.bounds(::isBlue).show()}")
            line()
            line("Control, an image with the same modifier: a red 8 x 8 dp image with IconModifier.scale(factor(2f)) in the same row.")
            val image = jewelIcon(32) {
                row {
                    image("findings/red8.svg", loader, IconModifier.scale(factor(2f)))
                    image("findings/blue8.svg", loader)
                }
            }
            line("  image: red ${image.bounds(::isRed).show()}, blue ${image.bounds(::isBlue).show()}")
            line()
            assertContentEquals(intArrayOf(0, 0, 4, 4), scaled.bounds(::isRed), "the scaled shape paints at its unscaled 4 x 4 px")
            assertEquals(8, scaled.bounds(::isBlue)!![0], "the next layer starts after the shape's scaled 8 px")
            assertEquals(4, plain.bounds(::isBlue)!![0])
            assertEquals(8, circle.bounds(::isBlue)!![0], "the scaled circle takes 8 px")
            circle.bounds(::isRed)!!.let { assertTrue(it[2] - it[0] <= 5 && it[3] - it[1] <= 5, "the scaled circle is painted at its unscaled 4 px diameter") }
            assertContentEquals(intArrayOf(0, 0, 16, 16), image.bounds(::isRed), "an image with the same modifier paints scaled")
            line("Result: the shape's scale doubles the space it takes (blue starts at 8 px, not 4 px), while the shape")
            line("is painted at its unscaled 4 x 4 px. A circle of radius 2 dp does the same: it takes 8 px and is painted about")
            line("4 px across. An image with the same modifier is painted at twice its size. Reproduced.")
        }

    @Test
    fun anImageIgnoresItsCutoutMargin() = evidence("22-image-cutout.txt", "Finding: icon shapes, an image ignores its cutout margin") {
        line("A solid blue 16 x 16 dp image, then a red 8 x 8 dp layer centred on it with IconModifier.cutoutMargin(2.dp).")
        line("With the cutout, the 2 px ring around the red square is cleared to transparent; without it, it stays blue.")
        line("The pixel at (3, 8) is in that ring, 1 px left of the red square (x 4..12).")
        val image = jewelIcon(16) {
            image("findings/blue16.svg", loader)
            image("findings/red8.svg", loader, IconModifier.align(IconAlign.Center).cutoutMargin(2.dp))
        }
        val shape = jewelIcon(16) {
            image("findings/blue16.svg", loader)
            shape(sRGB("#FF0000"), rectangle(8.dp, 8.dp), IconModifier.align(IconAlign.Center).cutoutMargin(2.dp))
        }
        val none = jewelIcon(16) {
            image("findings/blue16.svg", loader)
            image("findings/red8.svg", loader, IconModifier.align(IconAlign.Center))
        }
        line("  image layer with cutoutMargin(2.dp):  red ${image.bounds(::isRed).show()}, ring pixel (3, 8) = ${image.at(3, 8)}")
        line("  shape layer with cutoutMargin(2.dp) (control): red ${shape.bounds(::isRed).show()}, ring pixel (3, 8) = ${shape.at(3, 8)}")
        line("  image layer without a cutout margin:  red ${none.bounds(::isRed).show()}, ring pixel (3, 8) = ${none.at(3, 8)}")
        line()
        assertEquals("#FF0000FF", image.at(3, 8), "the image's cutout ring stays blue")
        assertEquals(none.at(3, 8), image.at(3, 8), "an image draws the same with and without a cutout margin")
        assertEquals(0, shape.getRGB(3, 8) ushr 24, "the shape's cutout ring is cleared")
        line("Result: the shape clears its cutout ring and the image does not; the image draws exactly as with no")
        line("cutout margin. Reproduced.")
    }
}
