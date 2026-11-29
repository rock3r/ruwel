// Finding: new-API icons have no @2x or size variants, and a missing dark file fails. Jewel's
// PathImageResourceLocation.resolve reads the path it is given, or its `_dark` file in a dark theme,
// and nothing else. The test writes small PNGs to a temporary folder, loads them through a class
// loader for that folder, and draws them with Jewel's new-API `Icon { image(...) }`.
@file:OptIn(ExperimentalTestApi::class)

package findings

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.unit.dp
import java.awt.image.BufferedImage
import java.io.File
import java.net.URLClassLoader
import java.nio.file.Files
import javax.imageio.ImageIO
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Icon

class Finding34IconVariantsTest {
    /** A folder of solid PNGs, by file name and colour, and a class loader that reads it. */
    private fun folder(vararg files: Pair<String, Pair<Int, Int>>): ClassLoader {
        val dir = Files.createTempDirectory("finding34").toFile()
        for ((name, spec) in files) {
            val (size, argb) = spec
            val img = BufferedImage(size, size, BufferedImage.TYPE_INT_ARGB)
            for (y in 0 until size) for (x in 0 until size) img.setRGB(x, y, argb)
            ImageIO.write(img, "png", File(dir, name).apply { parentFile.mkdirs() })
        }
        return URLClassLoader(arrayOf(dir.toURI().toURL()), null)
    }

    private val RED = 0xFFFF0000.toInt()
    private val BLUE = 0xFF0000FF.toInt()
    private val GREEN = 0xFF00FF00.toInt()

    /** [path] from [cl] drawn by Jewel's new-API `Icon` in a 16 dp box at [density], in a light or dark theme. */
    private fun draw(path: String, cl: ClassLoader, density: Float, isDark: Boolean): BufferedImage =
        renderCompose(16, 16, density) {
            IntUiTheme(isDark = isDark) {
                Box(Modifier.size(16.dp)) { Icon(contentDescription = null) { image(path, cl) } }
            }
        }

    @Test
    fun noVariantIsSelectedAndAMissingDarkFileFails() = evidence("34-icon-variants.txt", "Finding: new-API icons: no @2x or size variants, and a missing dark file fails") {
        line("Jewel's new-API Icon { image(path, classLoader) } in a 16 dp box. The PNGs are solid colours:")
        line("All under icons/: icon.png 16 px red, icon@2x.png 32 px blue, icon@20x20.png 20 px green, only.png 16 px red, with_dark.png red and with_dark_dark.png blue.")
        val cl = folder(
            "icons/icon.png" to (16 to RED), "icons/icon@2x.png" to (32 to BLUE), "icons/icon@20x20.png" to (20 to GREEN),
            "icons/only.png" to (16 to RED), "icons/with_dark.png" to (16 to RED), "icons/with_dark_dark.png" to (16 to BLUE),
        )
        val at2x = draw("icons/icon.png", cl, 2f, isDark = false)
        line("icon.png at density 2: the middle pixel is ${at2x.at(16, 16)} (red = icon.png, blue = icon@2x.png)")
        val explicit = draw("icons/icon@2x.png", cl, 2f, isDark = false)
        line("icon@2x.png named explicitly at density 2: ${explicit.at(16, 16)}")
        val withDark = draw("icons/with_dark.png", cl, 1f, isDark = true)
        line("with_dark.png in the dark theme: ${withDark.at(8, 8)} (blue = with_dark_dark.png)")
        var failure: Throwable? = null
        val onlyDark = try { draw("icons/only.png", cl, 1f, isDark = true) } catch (t: Throwable) { failure = t; null }
        val root = failure?.let { generateSequence(it) { c -> c.cause }.last() }
        line("only.png in the dark theme, with no only_dark.png: ${if (onlyDark != null) "drew ${onlyDark.at(8, 8)}" else "threw $root"}")
        assertEquals("#FFFF0000", at2x.at(16, 16), "at density 2 Jewel draws the 1x file, not icon@2x.png")
        assertEquals("#FF0000FF", explicit.at(16, 16), "an explicit path to the @2x file loads it")
        assertEquals("#FF0000FF", withDark.at(8, 8), "a dark theme selects the _dark file when there is one")
        assertTrue(root?.message?.contains("Resource not found: icons/only_dark.png") == true, "a dark theme fails when there is no _dark file")
        line()
        line("Result: Jewel's new-API resolver never picks icon@2x.png at density 2 (nor icon@20x20.png, which nothing asks for),")
        line("and in a dark theme it fails with \"Resource not found\" instead of falling back to the base file.")
    }
}
