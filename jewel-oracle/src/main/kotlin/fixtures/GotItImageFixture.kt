// Got It image: the harness fixture for a Jewel GotItTooltip with an image (GotItTooltip.kt
// ImageContent, jewel-ui 0.42): the image goes above the content, padded 4 dp above and 12 below,
// clipped to the balloon's corner radius and, with showBorder, outlined in imageBorderColor, at its
// pixel size taken as dp; the content takes the image's width, which turns off maxWidth and the
// widening. One button opens a tooltip with a bordered image and a maxWidth of 200 dp; a second one
// without a border, whose body would widen the tooltip to 328 dp without the image.
// Rune side: rune-intui/parity/src/fixtures/got_it_image.rs. Scenarios: scenarios/got_it_image/.
// The image: assets/got_it_image.png, 300 by 140 px.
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
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.gotit.GotItButtons
import org.jetbrains.jewel.ui.component.gotit.GotItImage
import org.jetbrains.jewel.ui.component.gotit.GotItTooltip
import org.jetbrains.jewel.ui.component.gotit.buildGotItBody

object GotItImageFixture : Fixture {
    override val name = "got_it_image"
    override val width = 720
    override val height = 340

    override val scenes = listOf(Scene("normal"))

    override val popups = listOf(
        oracle.PopupSpec("gim_border", anchor = "gim_border_open", shadow = 1f, marker = "gim_border_box", focusable = false),
        oracle.PopupSpec("gim_plain", anchor = "gim_plain_open", shadow = 1f, marker = "gim_plain_box", focusable = false),
    )

    private const val BORDER_TEXT = "An image goes above the text."
    private const val PLAIN_TEXT = "Without its image, this tip would take five lines at 280 dp and widen to 328 dp. " +
        "With the image, its text is as wide as the image, whatever its length, and it wraps there instead."

    /** Each tooltip's body text, by its whole text, under its popup; it exists only while the tooltip is open. */
    override val derivedKeys = listOf(
        oracle.DerivedKey("gim_border_body", "gim_border", "", BORDER_TEXT, lazy = true),
        oracle.DerivedKey("gim_plain_body", "gim_plain", "", PLAIN_TEXT, lazy = true),
        // Each image, by its content description, under its popup.
        oracle.DerivedKey("gim_border_image", "gim_border", "image", "A sample image", lazy = true),
        oracle.DerivedKey("gim_plain_image", "gim_plain", "image", "A sample image", lazy = true),
    )

    private var border by mutableStateOf(false)
    private var plain by mutableStateOf(false)

    @Composable
    override fun Content() {
        remember { reset() }
        IntUiTheme(isDark = false) {
            Box(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground)) {
                Box(Modifier.offset(20.dp, 20.dp)) {
                    GotItTooltip(body = buildGotItBody { append(BORDER_TEXT) }, visible = border, onDismiss = { border = false },
                        modifier = Modifier.testTag("gim_border_box"), buttons = GotItButtons.None, maxWidth = 200.dp,
                        image = GotItImage("got_it_image.png", "A sample image", showBorder = true)) {
                        OutlinedButton({ border = !border }, Modifier.testTag("gim_border_open")) { Text("Border") }
                    }
                }
                Box(Modifier.offset(380.dp, 20.dp)) {
                    GotItTooltip(body = buildGotItBody { append(PLAIN_TEXT) }, visible = plain, onDismiss = { plain = false },
                        modifier = Modifier.testTag("gim_plain_box"), buttons = GotItButtons.None,
                        image = GotItImage("got_it_image.png", "A sample image", showBorder = false)) {
                        OutlinedButton({ plain = !plain }, Modifier.testTag("gim_plain_open")) { Text("Plain") }
                    }
                }
            }
        }
    }

    override fun reset() { border = false; plain = false }

    override fun observe(into: JsonObjectBuilder) {
        into.put("gim_border_shown", border)
        into.put("gim_plain_shown", plain)
    }
}
