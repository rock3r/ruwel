// Tab strips: Jewel's TabStrip (Int UI standalone), a light block and a dark block. Each has a
// default tab strip 300 dp wide with six closable tabs, which overflow it, and an editor tab strip
// with three tabs, the last not closable. Tab 2, File 1 and File 2 have icons. Rune side: rune-intui/parity/src/fixtures/tab_strips.rs.
// Scenarios: scenarios/tab_strips/.
//
// The scrollbar style is macOS's always visible one, set explicitly, so the system's "Show scroll
// bars" preference doesn't change the oracle. Jewel's tabs take no modifier, so the fixture gives
// them derived keys (#170).
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.macOs
import org.jetbrains.jewel.intui.standalone.styling.tabStripMacOsDark
import org.jetbrains.jewel.intui.standalone.styling.tabStripMacOsLight
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.SimpleTabContent
import org.jetbrains.jewel.ui.component.TabData
import org.jetbrains.jewel.ui.component.TabStrip
import org.jetbrains.jewel.ui.component.styling.ScrollbarStyle
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility.AlwaysVisible
import org.jetbrains.jewel.ui.component.styling.TabStyle
import org.jetbrains.jewel.ui.component.styling.TrackClickBehavior
import org.jetbrains.jewel.ui.icon.IconKey
import org.jetbrains.jewel.ui.icons.AllIconsKeys
import org.jetbrains.jewel.ui.theme.defaultTabStyle
import org.jetbrains.jewel.ui.theme.editorTabStyle

object TabStripsFixture : Fixture {
    override val name = "tab_strips"
    override val width = 440
    override val height = 240

    override val scenes = listOf(Scene("normal"))

    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        (1..6).map { oracle.DerivedKey("${p}default_tab_$it", "${p}default_strip", "tab", "Tab $it") } +
            (1..3).map { oracle.DerivedKey("${p}editor_tab_$it", "${p}editor_strip", "tab", "File $it") } +
            // Each tab's close icon, a button named "Close tab", under the tab's own derived key
            // (#196, #253): every icon has the same role and name, so the strip's tag can't pick one
            // out. An editor tab shows its icon only while it is selected or hovered, so those keys
            // are lazy: they may match no node.
            (1..6).map { oracle.DerivedKey("${p}default_tab_${it}_close", "${p}default_tab_$it", "button", "Close tab") } +
            (1..3).map { oracle.DerivedKey("${p}editor_tab_${it}_close", "${p}editor_tab_$it", "button", "Close tab", lazy = true) }
    }

    /** The selected tab of each strip, light default, light editor, dark default, dark editor. */
    private val selected = Array(4) { mutableStateOf(0) }
    /** How many times each strip's tabs asked to close. */
    private val closed = IntArray(4)

    /** [base] with macOS's always visible tab strip scrollbar. */
    @Composable
    private fun pinned(base: TabStyle): TabStyle {
        val scrollbar =
            if (JewelTheme.isDark) {
                ScrollbarStyle.tabStripMacOsDark(trackClickBehavior = TrackClickBehavior.JumpToSpot, scrollbarVisibility = AlwaysVisible.macOs())
            } else {
                ScrollbarStyle.tabStripMacOsLight(trackClickBehavior = TrackClickBehavior.JumpToSpot, scrollbarVisibility = AlwaysVisible.macOs())
            }
        return TabStyle(base.colors, base.metrics, base.icons, base.contentAlpha, scrollbar)
    }

    @Composable
    private fun Strip(index: Int, tag: String, labels: List<String>, icons: Map<Int, IconKey>, editor: Boolean, style: TabStyle) {
        var sel by selected[index]
        val tabs = labels.mapIndexed { i, label ->
            val closable = !(editor && i == labels.lastIndex)
            val content: @Composable org.jetbrains.jewel.ui.component.TabContentScope.(org.jetbrains.jewel.ui.component.TabState) -> Unit =
                { state -> SimpleTabContent(label, state, iconKey = icons[i]) }
            if (editor) {
                TabData.Editor(selected = sel == i, content = content, closable = closable, onClose = { closed[index]++ }, onClick = { sel = i })
            } else {
                TabData.Default(selected = sel == i, content = content, closable = closable, onClose = { closed[index]++ }, onClick = { sel = i })
            }
        }
        TabStrip(tabs, pinned(style), Modifier.testTag(tag).width(300.dp))
    }

    @Composable
    private fun Block(prefix: String, first: Int) {
        Column(
            Modifier.fillMaxWidth().height(120.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Strip(first, "${prefix}default_strip", (1..6).map { "Tab $it" }, mapOf(1 to AllIconsKeys.General.Settings), editor = false, JewelTheme.defaultTabStyle)
            Strip(first + 1, "${prefix}editor_strip", (1..3).map { "File $it" }, mapOf(0 to AllIconsKeys.FileTypes.Text, 1 to AllIconsKeys.FileTypes.Json), editor = true, JewelTheme.editorTabStyle)
        }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("", 0) }
            IntUiTheme(isDark = true) { Block("dark_", 2) }
        }
    }

    override fun reset() {
        selected.forEach { it.value = 0 }
        closed.fill(0)
    }

    override fun observe(into: JsonObjectBuilder) {
        val names = listOf("default", "editor", "dark_default", "dark_editor")
        for ((i, n) in names.withIndex()) {
            into.put("${n}_selected", selected[i].value)
            into.put("${n}_closed", closed[i])
        }
    }
}
