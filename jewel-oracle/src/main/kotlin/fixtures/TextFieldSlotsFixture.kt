// Text field slots: Jewel's TextField (Int UI standalone) with leading and trailing content, a light
// block and a dark block. Each block has three 104 dp fields: an empty search field with a search icon
// before its placeholder, a field holding 12 with a "px" unit after it, and the same unit field
// disabled, which shows the colour a slot's Text takes in a disabled field (#444).
// Rune side: rune-intui/parity/src/fixtures/text_field_slots.rs. Scenarios: scenarios/text_field_slots/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Icon
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.TextField
import org.jetbrains.jewel.ui.icons.AllIconsKeys

object TextFieldSlotsFixture : Fixture {
    override val name = "text_field_slots"
    override val width = 352
    override val height = 112

    override val scenes = listOf(Scene("normal"))

    // No ControlStates, as in TextFieldsFixture: Jewel's InputField takes its hover from an
    // interaction source of its own.

    private val names = listOf("slot_search", "slot_unit", "slot_unit_disabled", "dark_slot_search", "dark_slot_unit", "dark_slot_unit_disabled")

    /** The search field, the unit field and the disabled unit field, light then dark. */
    private var edits = initial()

    private fun initial() = (0..1).flatMap { listOf(TextFieldState(""), TextFieldState("12"), TextFieldState("12")) }

    @Composable
    private fun Block(dark: Boolean) {
        val n = if (dark) 3 else 0
        Row(
            Modifier.fillMaxWidth().height(56.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.Top,
        ) {
            TextField(
                edits[n],
                Modifier.width(104.dp).testTag(names[n]),
                placeholder = { Text("Search") },
                leadingIcon = { Icon(AllIconsKeys.Actions.Search, contentDescription = null, Modifier.padding(end = 8.dp)) },
            )
            TextField(
                edits[n + 1],
                Modifier.width(104.dp).testTag(names[n + 1]),
                trailingIcon = { Text("px", Modifier.padding(start = 8.dp)) },
            )
            TextField(
                edits[n + 2],
                Modifier.width(104.dp).testTag(names[n + 2]),
                enabled = false,
                trailingIcon = { Text("px", Modifier.padding(start = 8.dp)) },
            )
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

    override fun reset() { edits = initial() }

    override fun observe(into: JsonObjectBuilder) {
        names.forEachIndexed { i, name -> into.put("${name}_text", edits[i].text.toString()) }
    }
}
