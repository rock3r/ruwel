// Glyph offsets: plain body texts, one per row, chosen so that the letter r starts at many different
// fractions of a pixel along the line (#449). Light theme only, rows on whole pixels.
// Rune side: rune-intui/parity/src/fixtures/glyph_offsets.rs.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Text

object GlyphOffsetsFixture : Fixture {
    override val name = "glyph_offsets"
    override val width = 200
    override val height = 176

    override val scenes = listOf(Scene("normal"))

    private val texts = listOf(
        "glyph_r" to "r",
        "glyph_E" to "E",
        "glyph_er" to "Er",
        "glyph_err" to "Err",
        "glyph_error" to "Error",
        "glyph_rrrrrrrr" to "rrrrrrrr",
        "glyph_terror" to "Terror",
        "glyph_mirror" to "Mirror",
    )

    @Composable
    override fun Content() {
        IntUiTheme(isDark = false) {
            Column(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(8.dp)) {
                for ((key, label) in texts) {
                    Row(Modifier.height(20.dp), verticalAlignment = Alignment.Top) {
                        Text(label, Modifier.testTag(key))
                    }
                }
            }
        }
    }

    override fun reset() {}

    override fun observe(into: JsonObjectBuilder) {}
}
