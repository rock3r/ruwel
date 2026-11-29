// Findings on the icon palette of Jewel's painter-hints pipeline, the one `Icon(key = ...)` uses:
// "short hex colours read each digit as a whole channel" (31), "the `Tree.iconColor` key itself is
// never applied" (32), and "keys written as colours are accepted but never applied" (33). Each test
// draws a real `Icon` headless and reads its pixels. The theme palette goes through
// IntUiTheme(theme = lightThemeDefinition(iconData = ...)), as a standalone app gives it.
@file:OptIn(ExperimentalTestApi::class)

package findings

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.unit.dp
import java.awt.image.BufferedImage
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.foundation.theme.ThemeIconData
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.intui.standalone.theme.default
import org.jetbrains.jewel.intui.standalone.theme.lightThemeDefinition
import org.jetbrains.jewel.ui.ComponentStyling
import org.jetbrains.jewel.ui.component.Icon
import org.jetbrains.jewel.ui.icon.PathIconKey
import org.jetbrains.jewel.ui.painter.PainterHint
import org.jetbrains.jewel.ui.painter.hints.ColorBasedPaletteReplacement

class IconPaletteFindingsTest {
    /** [path] drawn by `Icon(key = PathIconKey(path))` at 16 dp in the light theme with the icon [palette] and [hint]. */
    private fun draw(path: String, palette: Map<String, String?> = emptyMap(), hint: PainterHint = PainterHint.None): BufferedImage =
        renderCompose(16, 16) {
            val theme = JewelTheme.lightThemeDefinition(iconData = ThemeIconData(emptyMap(), palette, emptyMap()))
            IntUiTheme(theme = theme, styling = ComponentStyling.default()) {
                Box(Modifier.size(16.dp)) { Icon(PathIconKey(path, Evidence::class.java), contentDescription = null, hint = hint) }
            }
        }

    /** The colour of the middle of [img], #AARRGGBB. */
    private fun centre(img: BufferedImage) = img.at(8, 8)

    @Test
    fun shortHexColoursReadEachDigitAsAChannel() = evidence("31-short-hex.txt", "Finding: icon palette by colour reads short hex colours digit by digit") {
        line("Icon(key = PathIconKey(...), hint = ColorBasedPaletteReplacement(map)), 16 dp, light theme.")
        line("Two icons: a 16 x 16 rect with fill=\"#ffffff\" and the same rect with fill=\"#fff\".")
        val whiteToRed = ColorBasedPaletteReplacement(mapOf(Color.White to Color.Red))
        val long = centre(draw("findings/palette/long-white.svg", hint = whiteToRed))
        val short = centre(draw("findings/palette/short-white.svg", hint = whiteToRed))
        line("Map white (#FFFFFF) to red: #ffffff draws $long, #fff draws $short")
        val fifteenToRed = ColorBasedPaletteReplacement(mapOf(Color(red = 15, green = 15, blue = 15) to Color.Red))
        val shortAs15 = centre(draw("findings/palette/short-white.svg", hint = fifteenToRed))
        line("Map rgb(15, 15, 15) (#0F0F0F) to red: #fff draws $shortAs15")
        assertEquals("#FFFF0000", long, "the full spelling of white matches the white entry")
        assertEquals("#FFFFFFFF", short, "the short spelling of white does not match the white entry")
        assertEquals("#FFFF0000", shortAs15, "#fff matches the entry for rgb(15, 15, 15)")
        line()
        line("Result: Jewel reads #fff as rgb(15, 15, 15), not rgb(255, 255, 255), so a palette entry for white misses it.")
    }

    @Test
    fun theTreeIconColorKeyIsNeverApplied() = evidence("32-tree-icon-color.txt", "Finding: icon palette: the Tree.iconColor key itself is never applied") {
        line("Icon(key = PathIconKey(...)), 16 dp, light theme. Two tree arrows under a com/intellij/ide/ui/laf/icons/ path,")
        line("so Jewel gives them the tree palette: treeCollapsed.svg filled with #808080 (Tree.iconColor in the IntelliJ palette)")
        line("and treeExpanded.svg filled with #AFB1B3 (Tree.iconColor.Dark).")
        val dir = "findings/palette/com/intellij/ide/ui/laf/icons"
        val plain = mapOf<String, String?>("Tree.iconColor" to "#FF0000")
        val dark = mapOf<String, String?>("Tree.iconColor.Dark" to "#FF0000")
        val collapsedPlain = centre(draw("$dir/treeCollapsed.svg", plain))
        val collapsedDark = centre(draw("$dir/treeCollapsed.svg", dark))
        val expandedDark = centre(draw("$dir/treeExpanded.svg", dark))
        line("Palette {Tree.iconColor: #FF0000}:      treeCollapsed (#808080) draws $collapsedPlain")
        line("Palette {Tree.iconColor.Dark: #FF0000}: treeCollapsed (#808080) draws $collapsedDark, treeExpanded (#AFB1B3) draws $expandedDark")
        assertEquals("#FF808080", collapsedPlain, "the exact Tree.iconColor key changes nothing")
        assertEquals("#FF808080", collapsedDark, "Tree.iconColor.Dark does not recolour the light arrow colour")
        assertEquals("#FFFF0000", expandedDark, "Tree.iconColor.Dark recolours #AFB1B3, the dark source colour, also in a light theme")
        line()
        line("Result: the tree palette takes only keys that start with \"Tree.iconColor.\" (with the dot). Tree.iconColor")
        line("itself is dropped, so no theme key recolours a light arrow's #808080.")
    }

    @Test
    fun keysWrittenAsColoursAreNeverApplied() = evidence("33-hex-keys.txt", "Finding: icon palette: keys written as colours are accepted but never applied") {
        line("Icon(key = PathIconKey(...)), 16 dp, light theme, with the icon palette of the theme definition.")
        val hexKey = mapOf<String, String?>("#6C707E" to "#3574F0")
        val rect = centre(draw("findings/palette/grey-6c707e.svg", hexKey))
        line("Palette {\"#6C707E\": \"#3574F0\"}: a rect filled with #6C707E draws $rect")
        val settings = draw("expui/general/settings.svg", hexKey)
        val settingsPlain = draw("expui/general/settings.svg")
        fun colours(img: BufferedImage) = (0 until 16).flatMap { y -> (0 until 16).map { x -> img.getRGB(x, y) } }.filter { it ushr 24 == 255 }.toSet()
        val blue = 0xFF3574F0.toInt()
        val grey = 0xFF6C707E.toInt()
        line("expui/general/settings.svg with the palette: opaque colours ${colours(settings).map(::hex).sorted()}")
        line("expui/general/settings.svg without it:       opaque colours ${colours(settingsPlain).map(::hex).sorted()}")
        val named = centre(draw("findings/palette/actions-red.svg", mapOf("Actions.Red" to "#3574F0")))
        line("Control, palette {\"Actions.Red\": \"#3574F0\"}: a rect filled with #DB5860 (Actions.Red) draws $named")
        assertEquals("#FF6C707E", rect, "the #6C707E key does not recolour #6C707E")
        assertTrue(grey in colours(settings) && blue !in colours(settings), "settings.svg keeps its #6C707E grey")
        assertEquals(settings.let(::colours), settingsPlain.let(::colours), "the palette changes nothing in settings.svg")
        assertEquals("#FF3574F0", named, "a named key on the same path does recolour")
        line()
        line("Result: a key written as a colour reaches the ui palette, but its lookup in the IntelliJ palette fails and the entry")
        line("is dropped. A named key such as Actions.Red works on the same path.")
    }
}
