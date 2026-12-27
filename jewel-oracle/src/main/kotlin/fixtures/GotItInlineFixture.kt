// Got It inline: the harness fixture for the inline content of a Jewel GotItTooltip's body
// (GotItTooltipBody.kt buildInlineContent, jewel-ui 0.42): code, an icon and a browser link, each a
// placeholder of a fixed size in em in the text's flow. One button opens a tooltip whose body has
// all three; a second opens one whose code wraps onto its second line, and a third the same
// two lines in plain text.
// Rune side: rune-intui/parity/src/fixtures/got_it_inline.rs. Scenarios: scenarios/got_it_inline/.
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
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Icon
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.gotit.GotItButtons
import org.jetbrains.jewel.ui.component.gotit.GotItTooltip
import org.jetbrains.jewel.ui.component.gotit.buildGotItBody
import org.jetbrains.jewel.ui.icons.AllIconsKeys

object GotItInlineFixture : Fixture {
    override val name = "got_it_inline"
    override val width = 520
    override val height = 300

    override val scenes = listOf(Scene("normal"))

    override val popups = listOf(
        oracle.PopupSpec("gii_mixed", anchor = "gii_mixed_open", shadow = 1f, marker = "gii_mixed_box", focusable = false),
        oracle.PopupSpec("gii_wrap", anchor = "gii_wrap_open", shadow = 1f, marker = "gii_wrap_box", focusable = false),
        oracle.PopupSpec("gii_plain", anchor = "gii_plain_open", shadow = 1f, marker = "gii_plain_box", focusable = false),
    )

    private const val MIXED_TEXT = "Run gradle build Run or read the guide \u2197"
    private const val WRAP_TEXT = "Settings are in the project's settings.gradle.kts file."

    /** Each tooltip's body text, by its whole text with the inline content's alternate text, under its
     * popup; it exists only while the tooltip is open. */
    override val derivedKeys = listOf(
        oracle.DerivedKey("gii_mixed_body", "gii_mixed", "", MIXED_TEXT, lazy = true),
        oracle.DerivedKey("gii_wrap_body", "gii_wrap", "", WRAP_TEXT, lazy = true),
        oracle.DerivedKey("gii_plain_body", "gii_plain", "", WRAP_TEXT, lazy = true),
        // The browser link: the second node under the body's text with no name, after the code's
        // placeholder (the icon has one).
        oracle.DerivedKey("gii_mixed_link", "gii_mixed_body", "", "", lazy = true, unnamed = 1),
    )

    private var mixed by mutableStateOf(false)
    private var wrap by mutableStateOf(false)
    private var plain by mutableStateOf(false)

    private val mixedBody = buildGotItBody {
        append("Run ")
        code("gradle build")
        append(" ")
        icon("Run") { Icon(AllIconsKeys.Actions.Execute, contentDescription = "Run") }
        append(" or ")
        browserLink("read the guide", "https://example.com")
    }

    private val wrapBody = buildGotItBody {
        append("Settings are in the project's ")
        code("settings.gradle.kts")
        append(" file.")
    }

    // The control: the same two lines with plain text in place of the code, to see how much the
    // code's 1.3 em placeholder adds to its line.
    private val plainBody = buildGotItBody {
        append("Settings are in the project's settings.gradle.kts file.")
    }

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Box(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground)) {
                Box(Modifier.offset(20.dp, 20.dp)) {
                    GotItTooltip(body = mixedBody, visible = mixed, onDismiss = { mixed = false },
                        modifier = Modifier.testTag("gii_mixed_box"), buttons = GotItButtons.None) {
                        OutlinedButton({ mixed = !mixed }, Modifier.testTag("gii_mixed_open")) { Text("Mixed") }
                    }
                }
                Box(Modifier.offset(20.dp, 140.dp)) {
                    GotItTooltip(body = wrapBody, visible = wrap, onDismiss = { wrap = false },
                        modifier = Modifier.testTag("gii_wrap_box"), buttons = GotItButtons.None, maxWidth = 200.dp) {
                        OutlinedButton({ wrap = !wrap }, Modifier.testTag("gii_wrap_open")) { Text("Wrap") }
                    }
                }
                Box(Modifier.offset(280.dp, 140.dp)) {
                    GotItTooltip(body = plainBody, visible = plain, onDismiss = { plain = false },
                        modifier = Modifier.testTag("gii_plain_box"), buttons = GotItButtons.None, maxWidth = 200.dp) {
                        OutlinedButton({ plain = !plain }, Modifier.testTag("gii_plain_open")) { Text("Plain") }
                    }
                }
            }
        }
    }

    override fun reset() { mixed = false; wrap = false; plain = false }

    override fun observe(into: JsonObjectBuilder) {
        into.put("gii_mixed_shown", mixed)
        into.put("gii_wrap_shown", wrap)
        into.put("gii_plain_shown", plain)
    }
}
