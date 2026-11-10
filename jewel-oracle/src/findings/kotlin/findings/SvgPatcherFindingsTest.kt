// Findings on the new icon API's SVG patcher, with the same SVG drawn by Jewel's `Icon` and by the
// platform's Swing frontend (ProxySvgPatcher in icons-impl-intellij 263.7307.200, through the
// platform's loadSvg in util-ui 263.7307.200): "path filters are never applied, by Jewel or by the
// platform" and "the IDE's Swing side does not patch the root <svg> element, and Jewel does".
package findings

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.intellij.platform.icons.design.SvgPatcherDesigner
import com.intellij.platform.icons.impl.patchers.DefaultSvgPatcher
import com.intellij.platform.icons.modifiers.IconModifier
import com.intellij.platform.icons.modifiers.patchSvg
import com.intellij.platform.icons.patchers.svgPatcher
import java.awt.image.BufferedImage
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Icon

class SvgPatcherFindingsTest {
    private fun jewel(file: String, patch: SvgPatcherDesigner.() -> Unit): BufferedImage = renderCompose(16, 16) {
        IntUiTheme(isDark = false) {
            Box(Modifier.size(16.dp)) {
                Icon(contentDescription = null) { image("findings/$file", loader, IconModifier.patchSvg(patch)) }
            }
        }
    }

    private fun swing(file: String, patch: SvgPatcherDesigner.() -> Unit): BufferedImage =
        renderSwing(file, resource(file), 1f, swingPatcherProvider(svgPatcher(patch) as DefaultSvgPatcher))

    private fun swingUnpatched(file: String): BufferedImage = renderSwing(file, resource(file), 1f, null)

    @Test
    fun pathFiltersAreNeverApplied() = evidence("03-path-filters.txt", "Finding: SVG patcher, path filters are never applied") {
        jewel("two-rects.svg") { }
        line("two-rects.svg: root fill=\"none\"; left rect fill=\"#00FF00\"; right rect without fill (so it inherits none).")
        line("Pixels: left rect at (4, 8), right rect at (12, 8).")
        line()
        val cases = listOf<Pair<String, SvgPatcherDesigner.() -> Unit>>(
            "filter(\"rect\") { replace(\"fill\", \"#FF0000\") }" to { filter("rect") { replace("fill", "#FF0000") } },
            "filter(\"svg/rect\") { replace(\"fill\", \"#FF0000\") }" to { filter("svg/rect") { replace("fill", "#FF0000") } },
            "filter(\"/svg/rect[1]\") { replace(\"fill\", \"#FF0000\") }" to { filter("/svg/rect[1]") { replace("fill", "#FF0000") } },
            "filter(\"*\") { set(\"fill\", \"#FF0000\") }" to { filter("*") { set("fill", "#FF0000") } },
        )
        val none = jewel("two-rects.svg") { }
        val noneSwing = swingUnpatched("two-rects.svg")
        line("No patch:  Jewel left ${none.at(4, 8)} right ${none.at(12, 8)};  Swing left ${noneSwing.at(4, 8)} right ${noneSwing.at(12, 8)}")
        for ((label, patch) in cases) {
            val p = svgPatcher(patch) as DefaultSvgPatcher
            val j = jewel("two-rects.svg", patch)
            val s = swing("two-rects.svg", patch)
            line(label)
            line("  recorded: operations=${p.operations}, filteredOperations=${p.filteredOperations}")
            line("  Jewel: left ${j.at(4, 8)} right ${j.at(12, 8)};  Swing: left ${s.at(4, 8)} right ${s.at(12, 8)}")
            assertTrue(p.operations.isEmpty() && p.filteredOperations.size == 1, "filter records only a filtered operation")
            assertEquals(none.at(4, 8), j.at(4, 8)); assertEquals(none.at(12, 8), j.at(12, 8))
            assertEquals(noneSwing.at(4, 8), s.at(4, 8)); assertEquals(noneSwing.at(12, 8), s.at(12, 8))
        }
        line()
        line("Control, the same operation without a filter, replace(\"fill\", \"#FF0000\"):")
        val j = jewel("two-rects.svg") { replace("fill", "#FF0000") }
        val s = swing("two-rects.svg") { replace("fill", "#FF0000") }
        line("  Jewel: left ${j.at(4, 8)} right ${j.at(12, 8)};  Swing: left ${s.at(4, 8)} right ${s.at(12, 8)}")
        assertEquals("#FFFF0000", j.at(4, 8)); assertEquals("#FFFF0000", s.at(4, 8))
        line()
        line("Result: filter records its operations only in filteredOperations, and neither frontend draws anything")
        line("different from the unpatched icon, whichever path form is used, while the same operation unfiltered")
        line("recolours the rect in both. Reproduced for Jewel and for the platform's Swing frontend. Which elements a")
        line("path should select is not defined anywhere this run can see, so it shows only that no path form works.")
    }

    @Test
    fun theSwingSideDoesNotPatchTheRootSvgElementAndJewelDoes() =
        evidence("24-root-patching.txt", "Finding: SVG patcher, the Swing side does not patch the root <svg> element, and Jewel does") {
            line("root-fill.svg: the root <svg> has fill=\"#00FF00\"; its one rect has no fill and inherits it. Pixel (8, 8).")
            line("Jewel draws it through its own Icon; Swing through the platform's ProxySvgPatcher and loadSvg, the code")
            line("the IDE's Swing frontend runs for a new-API icon, not a local copy of the patcher.")
            line()
            val cases = listOf<Pair<String, SvgPatcherDesigner.() -> Unit>>(
                "no patch" to { },
                "remove(\"fill\")" to { remove("fill") },
                "replace(\"fill\", \"#FF0000\")" to { replace("fill", "#FF0000") },
            )
            val results = cases.map { (label, patch) ->
                val j = jewel("root-fill.svg", patch)
                val s = swing("root-fill.svg", patch)
                line("  $label: Jewel ${j.at(8, 8)}, Swing ${s.at(8, 8)}")
                j.at(8, 8) to s.at(8, 8)
            }
            line()
            assertEquals("#FF00FF00" to "#FF00FF00", results[0])
            assertEquals("#FF000000" to "#FF00FF00", results[1], "remove(fill): Jewel removes the root's fill, Swing keeps it")
            assertEquals("#FFFF0000" to "#FF00FF00", results[2], "replace(fill): Jewel replaces the root's fill, Swing keeps it")
            line("Result: with remove(\"fill\") Jewel draws the rect black (the SVG default, so the root lost its fill) and")
            line("Swing draws it green; with replace(\"fill\", ...) Jewel draws it red and Swing green. Jewel patches the root")
            line("<svg> element and the platform's Swing frontend does not. Reproduced. (Finding 4's control shows the same")
            line("on two-rects.svg: replace(\"fill\") turns the right rect, which inherits the root's fill, red in Jewel and")
            line("leaves it transparent in Swing.)")
        }
}
