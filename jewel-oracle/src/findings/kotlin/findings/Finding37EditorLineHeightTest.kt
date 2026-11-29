// Finding: the editor line height is computed from Inter, not JetBrains Mono. TextStyles.kt's
// computeJetBrainsMonoLineHeightPx loads fonts/inter/Inter-Regular.ttf. The test calls Jewel's
// JewelTheme.createEditorTextStyle at several sizes, compares its line height with the same formula
// (Jewel's public Font.computeLineHeightPx, times 0.87, rounded, times 1.2) on each font file, and
// draws three lines of editor text to check that the drawn height follows the style.
@file:OptIn(ExperimentalTestApi::class)

package findings

import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.sp
import java.awt.Font
import kotlin.math.roundToInt
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.intui.standalone.theme.createEditorTextStyle
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.computeLineHeightPx

class Finding37EditorLineHeightTest {
    private fun font(path: String) = loader.getResourceAsStream(path)!!.use { Font.createFont(Font.TRUETYPE_FONT, it) }
    private val inter = font("fonts/inter/Inter-Regular.ttf")
    private val mono = font("fonts/jetbrains-mono/JetBrainsMono-Regular.ttf")

    /** Jewel's editor formula on [font] at [size] px. */
    private fun formula(font: Font, size: Int) = (font.deriveFont(size.toFloat()).computeLineHeightPx() * 0.87f).roundToInt() * 1.2f

    /** The drawn height of [lines] lines of text in [JewelTheme.createEditorTextStyle] at [size] sp, at density 1. */
    private fun drawn(size: Int, lines: Int): Float {
        var h = 0f
        runSkikoComposeUiTest(size = androidx.compose.ui.geometry.Size(300f, 200f)) {
            setContent {
                IntUiTheme(isDark = false) {
                    Text((1..lines).joinToString("\n") { "val a$it = $it" }, Modifier.testTag("t"), style = JewelTheme.createEditorTextStyle(fontSize = size.sp))
                }
            }
            waitForIdle()
            h = onNodeWithTag("t").getBoundsInRoot().let { it.bottom - it.top }.value
        }
        return h
    }

    @Test
    fun theEditorLineHeightFollowsInter() = evidence("37-editor-line-height.txt", "Finding: the editor line height is computed from Inter, not JetBrains Mono") {
        line("JewelTheme.createEditorTextStyle(fontSize = N.sp).lineHeight, against round(Font.computeLineHeightPx() * 0.87) * 1.2")
        line("computed on Inter-Regular.ttf and on JetBrainsMono-Regular.ttf, the two files Jewel bundles.")
        line("size | style lineHeight | Inter formula | JetBrains Mono formula")
        val differ = mutableListOf<Int>()
        for (size in 10..20) {
            val style = JewelTheme.createEditorTextStyle(fontSize = size.sp).lineHeight.value
            val i = formula(inter, size)
            val m = formula(mono, size)
            line("%4d | %16.1f | %13.1f | %22.1f".format(size, style, i, m))
            assertEquals(i, style, 0.01f, "at $size sp the style's line height is the Inter formula")
            if (i != m) differ += size
        }
        line("Sizes where Inter and JetBrains Mono give different heights: $differ")
        assertTrue(differ.isNotEmpty(), "the wrong font changes the height at some sizes")
        val default = JewelTheme.createEditorTextStyle().lineHeight.value
        val three = drawn(13, 3)
        val four = drawn(13, 4)
        line("Default editor style (13 sp): lineHeight $default sp. Drawn at 13 sp, density 1: 3 lines $three px, 4 lines $four px,")
        line("so one more line adds ${four - three} px.")
        assertEquals(default, four - three, 0.5f, "each drawn line takes the style's line height")
        line()
        line("Result: at every size from 10 to 20 sp the editor line height equals the formula on Inter. It differs from the")
        line("formula on JetBrains Mono at ${differ.size} of these 11 sizes.")
    }
}
