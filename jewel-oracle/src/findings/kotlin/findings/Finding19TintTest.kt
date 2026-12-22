// Fixed in Jewel 0.45, and the test checks that it stays fixed: finding "Icon tint: Jewel and the IntelliJ Platform's Swing renderer paint different colours".
@file:OptIn(ExperimentalJewelApi::class)

package findings

import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Color
import com.intellij.platform.icons.design.sRGB
import com.intellij.platform.icons.impl.filters.TintBlend
import com.intellij.platform.icons.modifiers.IconModifier
import java.awt.image.BufferedImage
import kotlin.test.Test
import kotlin.test.assertEquals
import org.jetbrains.jewel.foundation.ExperimentalJewelApi
import org.jetbrains.jewel.ui.icon.tintColor
import org.jetbrains.jewel.ui.icon.toIconsBlendMode

/**
 * `tint-input.svg` is 16 x 4 px: opaque #6C707E, opaque white, #6C707E at 50 % opacity, and nothing
 * (transparent), 4 px each. Jewel draws it with `IconModifier.tintColor(#DB3B4B, mode)`. The other
 * side is the platform's [TintBlend], run over the pixels the platform's SVG loader draws. Since
 * Jewel 0.45's commit the Swing renderer's `AwtColorFilter` calls it for each pixel (`Convertors.kt`,
 * read in source: the published icons-impl-intellij 263.9005.84 is older and still has the HSB filter).
 */
class Finding19TintTest {
    private val tint = Color(0xFFDB3B4B)
    private val modes = listOf(BlendMode.SrcIn, BlendMode.Hue, BlendMode.Saturation, BlendMode.Luminosity, BlendMode.Color, BlendMode.Multiply)
    private val samples = listOf("opaque #6C707E" to 1, "opaque white" to 5, "50% #6C707E" to 9, "transparent" to 13)

    @Test
    fun jewelTintsAsThePlatformDefinesIt() = evidence("19-tint.txt", "Fixed finding: icon tint, Jewel and the Swing renderer paint different colours") {
        val input = renderSwing("tint-input.svg", resource("tint-input.svg"), 1f, null)
        line("Input pixels as the platform's SVG loader draws them (#AARRGGBB, not premultiplied):")
        line("  " + samples.joinToString("; ") { (name, x) -> "$name ${input.at(x, 1)}" })
        line("Tint colour #DB3B4B. Each cell: Jewel (Compose) / the platform's TintBlend, which the Swing renderer uses.")
        line()
        fun channel(argb: Int, shift: Int) = argb ushr shift and 0xff
        // Skia blends premultiplied pixels, so a half-transparent one can be a step or two away.
        fun near(a: Int, b: Int) = ((a ushr 24) == 0 && (b ushr 24) == 0) || listOf(24, 16, 8, 0).all { kotlin.math.abs(channel(a, it) - channel(b, it)) <= 2 }
        val differing = mutableListOf<String>()
        for (mode in modes) {
            val jewel: BufferedImage = jewelIcon(16) { image("findings/tint-input.svg", loader, IconModifier.tintColor(tint, mode)) }
            val blend = TintBlend(sRGB("#DB3B4B"), mode.toIconsBlendMode())
            val cells = samples.map { (name, x) ->
                val (j, s) = jewel.getRGB(x, 1) to blend.apply(input.getRGB(x, 1))
                if (!near(j, s)) differing += "$mode/$name"
                if (name == "transparent") assertEquals(0, j ushr 24, "$mode keeps a transparent pixel transparent")
                "$name ${hex(j)} / ${hex(s)}"
            }
            line("  $mode: " + cells.joinToString("; "))
        }
        line()
        assertEquals(emptyList(), differing, "Jewel paints the platform's tint")
        line("Result: Jewel paints the colours of TintBlend within 2 of 255 in every cell, and keeps transparent pixels")
        line("transparent. Before 0.45 Jewel used Skia's compositing modes and Swing an HSB filter, and they differed in 23")
        line("of the 24 cells. Fixed.")
    }
}
