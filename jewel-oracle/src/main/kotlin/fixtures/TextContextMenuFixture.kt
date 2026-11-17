// Text context menu: the harness fixture for Jewel's TextContextMenu, the menu a right-click opens on
// a text field: Cut, Copy and Paste with icons, a divider, and Select All (TextContextMenu.kt). The
// field holds "Hello brave world", and an Other button below it takes the focus away. The scenarios
// measure what a right press does to the field's focus, caret and selection, and what the items do.
// Jewel leaves Paste out when AWT is headless (CMP-9335), so the headless oracle's menu has no
// Paste; on screen it has one. The items are built by Compose, so they have derived keys under the
// menu, which is marked by Select all. The field gets a clipboard of its own, empty at each reset:
// Compose's desktop clipboard is the system's, which Cut and Copy would overwrite on the machine
// that runs the oracle, and which would carry text from one scenario to the next.
// Rune side: rune-intui/src/fixtures/text_context_menu.rs. Scenarios: scenarios/text_context_menu/.
@file:OptIn(ExperimentalFoundationApi::class)

package fixtures

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.ClipEntry
import androidx.compose.ui.platform.Clipboard
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.defaults
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.TextField
import org.jetbrains.jewel.ui.component.styling.PopupContainerMetrics

object TextContextMenuFixture : Fixture {
    override val name = "text_context_menu"
    override val width = 320
    override val height = 200

    override val scenes = listOf(Scene("normal"))

    private val shadow = PopupContainerMetrics.defaults().shadowSize.value

    /** The field's menu, anchored to the field, and marked by Select All. */
    override val popups = listOf(oracle.PopupSpec("tcm_menu", anchor = "tcm_field", shadow = shadow, marker = "tcm_select_all"))

    /** The items, by their text; they exist only while the menu is open. */
    override val derivedKeys = listOf(
        "tcm_cut" to "Cut⌘X", "tcm_copy" to "Copy⌘C", "tcm_paste" to "Paste⌘V", "tcm_select_all" to "Select all⌘A",
    ).map { (key, text) -> oracle.DerivedKey(key, "tcm_menu", "", text, lazy = true) }

    private var field = TextFieldState("Hello brave world")

    /** A clipboard in memory, in place of the system's, with a private AWT clipboard as its native one. */
    private class MemoryClipboard : Clipboard {
        var entry: ClipEntry? = null
        override suspend fun getClipEntry(): ClipEntry? = entry
        override suspend fun setClipEntry(clipEntry: ClipEntry?) { entry = clipEntry }
        @Deprecated("Use platform-specific extension to get platform reference")
        override val nativeClipboard: Any = java.awt.datatransfer.Clipboard("text_context_menu")
    }
    private var clipboard = MemoryClipboard()

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Column(
                Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                CompositionLocalProvider(LocalClipboard provides clipboard) {
                    TextField(field, Modifier.width(200.dp).testTag("tcm_field"))
                }
                OutlinedButton({}, Modifier.testTag("tcm_other")) { Text("Other") }
            }
        }
    }

    override fun reset() {
        field = TextFieldState("Hello brave world")
        clipboard = MemoryClipboard()
    }

    override fun observe(into: JsonObjectBuilder) {
        into.put("text", field.text.toString())
        putJsonArray(into, field.selection.start, field.selection.end)
    }

    private fun putJsonArray(into: JsonObjectBuilder, start: Int, end: Int) =
        into.putJsonArray("selection") { add(start); add(end) }
}
