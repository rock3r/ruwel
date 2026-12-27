// Text fields: Jewel's TextField (Int UI standalone) in its states, a light block and a dark block.
// Each block has two rows of three 104 dp fields: a field with text, an empty field with a
// placeholder and a disabled field; then a read-only field, a field with Outline.Error and one with
// Outline.Warning (#444). Return in a field with text counts a submit (onKeyboardAction, with ImeAction.Done). Rune side: rune-intui/parity/src/fixtures/text_fields.rs.
// Scenarios: scenarios/text_fields/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.KeyboardActionHandler
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.Outline
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.TextField

object TextFieldsFixture : Fixture {
    override val name = "text_fields"
    override val width = 352
    override val height = 176

    override val scenes = listOf(Scene("normal"))

    // No ControlStates: Jewel's InputField takes its hover from an interaction source of its own
    // (b/466012773), so a source passed in never hears the hover, and the on-screen state check
    // would refuse every step that rests the pointer on a field. The other text field fixtures do
    // the same.

    /** One field of a block: its key, initial text, placeholder, enabled, read-only and outline. */
    private class Field(val name: String, val text: String, val placeholder: String, val enabled: Boolean, val readOnly: Boolean, val outline: Outline)

    private val fields = listOf(
        Field("text", "Text", "", true, false, Outline.None),
        Field("empty", "", "Placeholder", true, false, Outline.None),
        Field("disabled", "Disabled", "", false, false, Outline.None),
        Field("read_only", "Read-only", "", true, true, Outline.None),
        Field("error", "Error", "", true, false, Outline.Error),
        Field("warning", "Warning", "", true, false, Outline.Warning),
    )

    /** The light block's fields, then the dark block's. */
    private var edits = initial()

    /** Returns pressed in the fields with text, light and dark. */
    private var submits = 0

    private fun initial(): List<TextFieldState> = (0..1).flatMap { fields.map { TextFieldState(it.text) } }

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
                        val k = key(dark, f.name)
                        TextField(
                            edits[base + i],
                            Modifier.width(104.dp).testTag(k),
                            enabled = f.enabled,
                            readOnly = f.readOnly,
                            outline = f.outline,
                            // Compose calls onKeyboardAction on Return only for an IME action other
                            // than Default, so a field that submits asks for Done.
                            keyboardOptions = if (f.name == "text") KeyboardOptions(imeAction = ImeAction.Done) else KeyboardOptions.Default,
                            onKeyboardAction = if (f.name == "text") KeyboardActionHandler { submits++ } else null,
                            placeholder = if (f.placeholder.isEmpty()) null else ({ Text(f.placeholder) }),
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
        edits = initial()
        submits = 0
    }

    override fun observe(into: JsonObjectBuilder) {
        into.put("submits", submits)
        for (dark in listOf(false, true)) {
            val base = if (dark) fields.size else 0
            fields.forEachIndexed { i, f ->
                val e = edits[base + i]
                into.put("${key(dark, f.name)}_text", e.text.toString())
                into.putJsonArray("${key(dark, f.name)}_selection") { add(e.selection.start); add(e.selection.end) }
            }
        }
    }
}
