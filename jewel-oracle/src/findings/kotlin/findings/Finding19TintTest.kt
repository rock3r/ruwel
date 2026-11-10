// Finding "Icon tint: Jewel and the IntelliJ Platform's Swing renderer paint different colours".
@file:OptIn(ExperimentalJewelApi::class)

package findings

import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Color
import com.intellij.platform.icons.modifiers.IconModifier
import java.awt.image.BufferedImage
import java.awt.image.RGBImageFilter
import kotlin.test.Test
import kotlin.test.assertEquals
import org.jetbrains.jewel.foundation.ExperimentalJewelApi
import org.jetbrains.jewel.ui.icon.tintColor
import org.jetbrains.jewel.ui.icon.toIconsBlendMode

/**
 * `tint-input.svg` is 16 x 4 px: opaque #6C707E, opaque white, #6C707E at 50 % opacity, and nothing
 * (transparent), 4 px each. Jewel draws it with `IconModifier.tintColor(#DB3B4B, mode)`; the Swing
 * side's tint is the platform's `AwtColorFilter` (icons-impl-intellij 263.7307.200, built through
 * its own `fromColorAndBlendMode`, which `toAwtFilter` uses), run over the pixels the platform's SVG
 * loader draws, as `SwingImageResourceHolder` does.
 */
class Finding19TintTest {
    private val tint = Color(0xFFDB3B4B)
    private val modes = listOf(BlendMode.SrcIn, BlendMode.Hue, BlendMode.Saturation, BlendMode.Luminosity, BlendMode.Color, BlendMode.Multiply)
    private val samples = listOf("opaque #6C707E" to 1, "opaque white" to 5, "50% #6C707E" to 9, "transparent" to 13)

    private fun awtFilter(mode: BlendMode): RGBImageFilter {
        val companion = Class.forName("com.intellij.platform.icons.impl.intellij.rendering.AwtColorFilter\$Companion")
        val outer = Class.forName("com.intellij.platform.icons.impl.intellij.rendering.AwtColorFilter")
        val instance = outer.getDeclaredField("Companion").apply { isAccessible = true }.get(null)
        val method = companion.declaredMethods.single { it.name == "fromColorAndBlendMode" }.apply { isAccessible = true }
        val color = com.intellij.platform.icons.design.sRGB("#DB3B4B")
        return method.invoke(instance, color, mode.toIconsBlendMode()) as RGBImageFilter
    }

    @Test
    fun jewelAndSwingTintDifferently() = evidence("19-tint.txt", "Finding: icon tint, Jewel and the Swing renderer paint different colours") {
        val input = renderSwing("tint-input.svg", resource("tint-input.svg"), 1f, null)
        line("Input pixels as the platform's SVG loader draws them (#AARRGGBB, not premultiplied):")
        line("  " + samples.joinToString("; ") { (name, x) -> "$name ${input.at(x, 1)}" })
        line("Tint colour #DB3B4B. Each cell: Jewel (Compose) / Swing (AwtColorFilter).")
        line()
        // Two fully transparent pixels draw the same whatever their RGB, so they count as equal.
        fun same(a: Int, b: Int) = a == b || ((a ushr 24) == 0 && (b ushr 24) == 0)
        val differing = mutableListOf<String>()
        var transparentColoured = 0
        for (mode in modes) {
            val jewel: BufferedImage = jewelIcon(16) { image("findings/tint-input.svg", loader, IconModifier.tintColor(tint, mode)) }
            val filter = awtFilter(mode)
            val cells = samples.map { (name, x) ->
                val jArgb = jewel.getRGB(x, 1)
                val sArgb = filter.filterRGB(x, 1, input.getRGB(x, 1))
                val j = hex(jArgb)
                val s = hex(sArgb)
                if (!same(jArgb, sArgb)) differing += "$mode/$name"
                if (name == "transparent" && (jewel.getRGB(x, 1) ushr 24) != 0) transparentColoured++
                "$name $j / $s"
            }
            line("  $mode: " + cells.joinToString("; "))
        }
        line()
        line("Cells where the two differ (two fully transparent pixels count as equal): ${differing.size} of ${modes.size * samples.size}: $differing")
        line("Modes where Jewel paints a pixel that was transparent: $transparentColoured")
        line()
        assertEquals(23, differing.size, "Jewel and Swing differ in 23 of the 24 cells")
        assertEquals(listOf("SrcIn/transparent"), modes.flatMap { m -> samples.map { "$m/${it.first}" } } - differing.toSet())
        assertEquals(5, transparentColoured, "Jewel colours the transparent pixel in five modes")
        line("Result: for the same pixels and the same tint, Jewel's Compose blend modes and the Swing side's HSB filter")
        line("give different colours in the cells listed above. The Swing filter keeps each pixel's alpha (it rewrites")
        line("RGB only), so it never colours a transparent pixel; Jewel's compositing modes are blends against the tint")
        line("colour and can. Reproduced as a difference between the two renderers. Which one is right depends on what")
        line("the API promises (compositing or alpha-preserving recolouring), which this run cannot settle.")
        assertEquals(0, (awtFilter(BlendMode.Multiply).filterRGB(13, 1, 0) ushr 24), "Swing keeps transparent pixels transparent")
    }
}
