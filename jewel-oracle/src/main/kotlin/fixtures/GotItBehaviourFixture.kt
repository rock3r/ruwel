// Got It behaviour: the harness fixture for what Jewel's GotItTooltip does on Escape and when it
// shows (GotItTooltip.kt:255-317, jewel-ui 0.42): onShow runs once each time it appears, and Escape
// on its anchor runs onEscapePress and then onDismiss. Two tooltips, each below its anchor:
// - escape: an outlined button that opens it; the tooltip has a Got It button.
// - combo: a list combo box as the anchor, which a button beside it shows the tooltip for: Escape
//   with the combo box's list open measures whose Escape it is.
// The timeout waits on the clock, and a timed fixture takes no key steps, so it has a fixture of its
// own (GotItTimeoutFixture). Rune side: rune-intui/parity/src/fixtures/got_it_behaviour.rs.
// Scenarios: scenarios/got_it_behaviour/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlin.time.Duration
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.styling.defaults
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.ListComboBox
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.gotit.GotItButton
import org.jetbrains.jewel.ui.component.gotit.GotItButtons
import org.jetbrains.jewel.ui.component.gotit.GotItTooltip
import org.jetbrains.jewel.ui.component.styling.PopupContainerMetrics

object GotItBehaviourFixture : Fixture {
    override val name = "got_it_behaviour"
    override val width = 520
    override val height = 300

    override val scenes = listOf(Scene("normal"))

    private const val BODY = "Press Tab to move to the next field."
    private val ITEMS = listOf("Alpha", "Beta", "Gamma")

    /** Each tooltip, anchored to its anchor, with its 1 dp shadow, marked by the test tag on its balloon. */
    override val popups = listOf(
        oracle.PopupSpec("gib_escape", anchor = "gib_escape_open", shadow = 1f, marker = "gib_escape_box", focusable = false),
        oracle.PopupSpec("gib_combo", anchor = "gib_combo_field", shadow = 1f, marker = "gib_combo_box", focusable = false),
        // The combo box's list, marked by its first item, which Jewel doesn't let the fixture tag.
        oracle.PopupSpec("gib_list", anchor = "gib_combo_field", shadow = PopupContainerMetrics.defaults().shadowSize.value,
            marker = "gib_list_0", focusable = false),
    )

    /** The tooltips' texts and buttons, by their text, under their popup; they exist only while it is open. */
    override val derivedKeys = listOf(
        oracle.DerivedKey("gib_escape_body", "gib_escape", "", BODY, lazy = true),
        oracle.DerivedKey("gib_escape_primary", "gib_escape", "button", "Got It", lazy = true),
        oracle.DerivedKey("gib_combo_body", "gib_combo", "", BODY, lazy = true),
    ) + ITEMS.mapIndexed { i, item -> oracle.DerivedKey("gib_list_$i", "gib_list", "", item, lazy = true) }

    private var escape by mutableStateOf(false)
    private var combo by mutableStateOf(false)
    private var choice by mutableIntStateOf(0)
    private var listOpen by mutableStateOf(false)
    /** What ran, in order: each tooltip's `<name>_shown`, `<name>_escape` and `<name>_dismissed`. */
    private val log = mutableListOf<String>()

    @Composable
    private fun Tip(name: String, visible: Boolean, hide: () -> Unit, timeout: Duration, buttons: Boolean, anchor: @Composable () -> Unit) {
        GotItTooltip(
            text = BODY,
            visible = visible,
            onDismiss = { log += "${name}_dismissed"; hide() },
            modifier = Modifier.testTag("gib_${name}_box"),
            buttons = if (buttons) GotItButtons(GotItButton("Got It") { log += "gib_${name}_primary" }) else GotItButtons.None,
            timeout = timeout,
            onShow = { log += "${name}_shown" },
            onEscapePress = { log += "${name}_escape" },
            content = anchor,
        )
    }

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Box(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground)) {
                Box(Modifier.offset(20.dp, 20.dp)) {
                    Tip("escape", escape, { escape = false }, Duration.INFINITE, buttons = true) {
                        OutlinedButton({ escape = !escape }, Modifier.testTag("gib_escape_open")) { Text("Escape") }
                    }
                }
                Box(Modifier.offset(20.dp, 160.dp)) {
                    Tip("combo", combo, { combo = false }, Duration.INFINITE, buttons = false) {
                        ListComboBox(ITEMS, choice, { choice = it }, Modifier.testTag("gib_combo_field").width(120.dp),
                            onPopupVisibleChange = { listOpen = it })
                    }
                }
                Box(Modifier.offset(280.dp, 160.dp)) {
                    OutlinedButton({ combo = !combo }, Modifier.testTag("gib_combo_open")) { Text("Combo tip") }
                }
            }
        }
    }

    override fun reset() {
        escape = false; combo = false; choice = 0; listOpen = false
        log.clear()
    }

    override fun observe(into: JsonObjectBuilder) {
        into.put("gib_escape_shown", escape)
        into.put("gib_combo_shown", combo)
        into.put("gib_list_open", listOpen)
        into.putJsonArray("log") { log.forEach { add(it) } }
    }
}
