// Fixed in Jewel 0.45, and the test checks that it stays fixed: finding "SVG patcher: `set` never overwrites, because the designer records it as `add`".
package findings

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.intellij.platform.icons.design.SvgPatcherDesigner
import com.intellij.platform.icons.impl.patchers.DefaultSvgPatcher
import com.intellij.platform.icons.impl.patchers.SvgPatchOperation
import com.intellij.platform.icons.modifiers.IconModifier
import com.intellij.platform.icons.modifiers.patchSvg
import com.intellij.platform.icons.patchers.svgPatcher
import kotlin.test.Test
import kotlin.test.assertEquals
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Icon

/**
 * `two-rects.svg` has a root `fill="none"`, a left rectangle with `fill="#00FF00"` and a right one
 * with no fill. A patch that writes `fill` unconditionally turns both red. One that writes it only
 * where it is absent leaves the left one green and turns the right one red.
 */
class Finding04SetIsAddTest {
    private val red = "#FFFF0000"
    private val green = "#FF00FF00"

    private fun jewel(patch: SvgPatcherDesigner.() -> Unit) = renderCompose(16, 16) {
        IntUiTheme(isDark = false) {
            Box(Modifier.size(16.dp)) {
                Icon(contentDescription = null) {
                    image("findings/two-rects.svg", Evidence::class.java.classLoader, IconModifier.patchSvg(patch))
                }
            }
        }
    }

    private fun swing(patch: SvgPatcherDesigner.() -> Unit) =
        renderSwing("two-rects.svg", resource("two-rects.svg"), 1f, swingPatcherProvider(svgPatcher(patch) as DefaultSvgPatcher))

    @Test
    fun setRecordsASetOperationAndOverwrites() = evidence("04-set-is-add.txt", "Fixed finding: SVG patcher, set is recorded as add") {
        // Render once first, so Jewel's standalone icon manager is installed before svgPatcher {} asks for it.
        jewel { }
        val set = svgPatcher { set("fill", "#FF0000") } as DefaultSvgPatcher
        val add = svgPatcher { add("fill", "#FF0000") } as DefaultSvgPatcher
        line("Operations the public designer records (com.intellij.platform.icons.patchers.svgPatcher):")
        line("  set(\"fill\", \"#FF0000\") -> ${set.operations}")
        line("  add(\"fill\", \"#FF0000\") -> ${add.operations}")
        line()
        line("two-rects.svg: root fill=\"none\"; left rect fill=\"#00FF00\"; right rect without fill.")
        line("Pixels (left rect at 4,8; right rect at 12,8):")
        val rows = listOf<Pair<String, SvgPatcherDesigner.() -> Unit>>(
            "set(\"fill\", \"#FF0000\")" to { set("fill", "#FF0000") },
            "add(\"fill\", \"#FF0000\")" to { add("fill", "#FF0000") },
            "replace(\"fill\", \"#FF0000\") (control)" to { replace("fill", "#FF0000") },
        )
        val results = rows.map { (label, patch) ->
            val j = jewel(patch)
            val s = swing(patch)
            line("  $label")
            line("    Jewel (Compose): left ${j.at(4, 8)}, right ${j.at(12, 8)}")
            line("    Swing (ProxySvgPatcher + loadSvg): left ${s.at(4, 8)}, right ${s.at(12, 8)}")
            listOf(j.at(4, 8), j.at(12, 8), s.at(4, 8), s.at(12, 8))
        }
        line()
        assertEquals(SvgPatchOperation.Operation.Set, set.operations.single().operation, "set records Set")
        assertEquals(SvgPatchOperation.Operation.Add, add.operations.single().operation, "add records Add")
        assertEquals(listOf(red, red, red, red), results[0], "set overwrites the left rect in both frontends")
        assertEquals(listOf(green, red, green, red), results[1], "add keeps the left rect green in both frontends")
        assertEquals(listOf(red, red, red, red), results[2].let { listOf(it[0], it[0], it[2], it[2]) }, "the control overwrites the left rect")
        line("Result: set records Operation.Set, and both frontends overwrite an existing fill. Before 0.45 it recorded")
        line("Operation.Add, the same as add, and kept it. Fixed.")
    }
}
