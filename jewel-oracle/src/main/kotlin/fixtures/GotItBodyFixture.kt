// Got It body: the harness fixture for a Jewel GotItTooltip's rich body (GotItTooltipBody.kt,
// jewel-ui 0.42) built with buildGotItBody: plain text, bold text and inline links, which run an
// action and are underlined while hovered. Two buttons each open a tooltip below them:
// - rich: one line, with a bold word and a link;
// - long: a body that wraps over three lines, with a bold phrase and a link.
// Rune side: rune-intui/parity/src/fixtures/got_it_body.rs. Scenarios: scenarios/got_it_body/.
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
import kotlinx.serialization.json.add
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.gotit.GotItButtons
import org.jetbrains.jewel.ui.component.gotit.GotItTooltip
import org.jetbrains.jewel.ui.component.gotit.buildGotItBody

object GotItBodyFixture : Fixture {
    override val name = "got_it_body"
    override val width = 520
    override val height = 300

    override val scenes = listOf(Scene("normal"))

    override val popups = listOf(
        oracle.PopupSpec("gib2_rich", anchor = "gib2_rich_open", shadow = 1f, marker = "gib2_rich_box", focusable = false),
        oracle.PopupSpec("gib2_long", anchor = "gib2_long_open", shadow = 1f, marker = "gib2_long_box", focusable = false),
    )

    private const val RICH_TEXT = "Press Tab to move on, or see the shortcuts."
    private const val LONG_TEXT = "Fields that are disabled are skipped, and a field with an error keeps the focus until the " +
        "error is fixed. Learn about validation before you start."

    /** Each tooltip's body text, by its whole text, under its popup; it exists only while the tooltip is open. */
    override val derivedKeys = listOf(
        oracle.DerivedKey("gib2_rich_body", "gib2_rich", "", RICH_TEXT, lazy = true),
        oracle.DerivedKey("gib2_long_body", "gib2_long", "", LONG_TEXT, lazy = true),
        // Each body's link: the one node under the body's text with no name.
        oracle.DerivedKey("gib2_rich_link", "gib2_rich_body", "", "", lazy = true, unnamed = 0),
        oracle.DerivedKey("gib2_long_link", "gib2_long_body", "", "", lazy = true, unnamed = 0),
    )

    private var rich by mutableStateOf(false)
    private var long by mutableStateOf(false)
    /** What ran, in order: each link's action, by its text. */
    private val log = mutableListOf<String>()

    private val richBody = buildGotItBody {
        append("Press ")
        bold("Tab")
        append(" to move on, or ")
        link("see the shortcuts") { log += "rich_link" }
        append(".")
    }

    private val longBody = buildGotItBody {
        append("Fields that are disabled are skipped, and ")
        bold("a field with an error keeps the focus")
        append(" until the error is fixed. ")
        link("Learn about validation") { log += "long_link" }
        append(" before you start.")
    }

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Box(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground)) {
                Box(Modifier.offset(20.dp, 20.dp)) {
                    GotItTooltip(body = richBody, visible = rich, onDismiss = { rich = false },
                        modifier = Modifier.testTag("gib2_rich_box"), buttons = GotItButtons.None) {
                        OutlinedButton({ rich = !rich }, Modifier.testTag("gib2_rich_open")) { Text("Rich") }
                    }
                }
                Box(Modifier.offset(20.dp, 140.dp)) {
                    GotItTooltip(body = longBody, visible = long, onDismiss = { long = false },
                        modifier = Modifier.testTag("gib2_long_box"), buttons = GotItButtons.None) {
                        OutlinedButton({ long = !long }, Modifier.testTag("gib2_long_open")) { Text("Long") }
                    }
                }
            }
        }
    }

    override fun reset() {
        rich = false; long = false
        log.clear()
    }

    override fun observe(into: JsonObjectBuilder) {
        into.put("gib2_rich_shown", rich)
        into.put("gib2_long_shown", long)
        into.putJsonArray("log") { log.forEach { add(it) } }
    }
}
