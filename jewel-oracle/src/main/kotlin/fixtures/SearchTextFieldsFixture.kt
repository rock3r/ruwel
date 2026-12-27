// Search text fields: Jewel's SearchTextField (Int UI standalone) in its states, a light block and a
// dark block (#537). Each block has two rows of three 160 dp fields: an empty field with Jewel's
// "Search" placeholder, a field with text and its clear button, and a field with a search history,
// which shows the history icon; then a field in the error style, a disabled field and a decorated
// field (undecorated = false). Escape doesn't clear a field, only the clear button does, as in
// Jewel. The history popup is out of scope here (it needs native popups, #389), so no step opens it.
// Rune side: rune-intui/parity/src/fixtures/search_text_fields.rs. Scenarios: scenarios/search_text_fields/.
@file:OptIn(ExperimentalJewelApi::class)

package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.text.input.TextFieldState
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.ExperimentalJewelApi
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.SearchTextField
import org.jetbrains.jewel.ui.component.SearchTextFieldState
import org.jetbrains.jewel.ui.component.rememberSearchTextFieldState

object SearchTextFieldsFixture : Fixture {
    override val name = "search_text_fields"
    override val width = 536
    override val height = 176

    override val scenes = listOf(Scene("normal"))

    // No ControlStates, as in the other text field fixtures: Jewel's InputField takes its hover
    // from an interaction source of its own (b/466012773).

    /** One field of a block: its key, initial text, history, error, enabled and decorated. */
    private class Field(val name: String, val text: String, val history: List<String>, val error: Boolean, val enabled: Boolean, val decorated: Boolean)

    private val fields = listOf(
        Field("search_empty", "", emptyList(), false, true, false),
        Field("search_text", "Query", emptyList(), false, true, false),
        Field("search_history", "", listOf("Older", "Oldest"), false, true, false),
        Field("search_error", "Missing", emptyList(), true, true, false),
        Field("search_disabled", "Disabled", emptyList(), false, false, false),
        Field("search_decorated", "Boxed", emptyList(), false, true, true),
    )

    /**
     * Jewel tags every clear button `Jewel.Search.Clear` and every history button
     * `Jewel.Search.SearchHistory`, so each takes a key derived from its field's, as Ruwel derives
     * them (#494). A clear button shows only while its field holds text, so its key may match no node.
     */
    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        fields.filter { it.text.isNotEmpty() }.map { oracle.DerivedKey("$p${it.name}.clear", "$p${it.name}", "button", "Clear", lazy = true) } +
            oracle.DerivedKey("${p}search_history.search_history", "${p}search_history", "button", "Search History")
    }

    /** The light block's fields, then the dark block's. */
    private val edits = (0..1).flatMap { fields.map { TextFieldState(it.text) } }

    private fun key(dark: Boolean, name: String) = if (dark) "dark_$name" else name

    @Composable
    private fun Block(dark: Boolean) {
        val base = if (dark) fields.size else 0
        Column(
            Modifier.fillMaxWidth().height(88.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            for (from in listOf(0, 3)) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.Top) {
                    for (i in from until from + 3) {
                        val f = fields[i]
                        val state: SearchTextFieldState = rememberSearchTextFieldState(edits[base + i])
                        SearchTextField(
                            state,
                            Modifier.width(160.dp).testTag(key(dark, f.name)),
                            enabled = f.enabled,
                            undecorated = !f.decorated,
                            history = f.history,
                            error = f.error,
                        )
                    }
                }
            }
        }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block(false) }
            IntUiTheme(isDark = true) { Block(true) }
        }
    }

    override fun reset() {
        for (dark in 0..1) fields.forEachIndexed { i, f -> edits[dark * fields.size + i].setTextAndPlaceCursorAtEnd(f.text) }
    }

    override fun observe(into: JsonObjectBuilder) {
        for (dark in listOf(false, true)) {
            val base = if (dark) fields.size else 0
            fields.forEachIndexed { i, f -> into.put("${key(dark, f.name)}_text", edits[base + i].text.toString()) }
        }
    }
}
