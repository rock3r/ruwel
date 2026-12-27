// Group headers: Jewel's GroupHeader (Int UI standalone), a light block and a dark block, each with
// a header, a header with a start and an end component, and a disabled header. Rune side:
// rune-intui/parity/src/fixtures/group_headers.rs. The start and end components are plain coloured squares,
// the same on both sides, so the check is about the header's own layout.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.GroupHeader

object GroupHeadersFixture : Fixture {
    override val name = "group_headers"
    override val width = 320
    override val height = 192

    override val scenes = listOf(Scene("normal"))

    @Composable
    private fun Block(prefix: String) {
        Column(
            Modifier.fillMaxWidth().height(96.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            GroupHeader("General", Modifier.testTag("${prefix}plain").fillMaxWidth())
            GroupHeader(
                "Appearance",
                Modifier.testTag("${prefix}slots").fillMaxWidth(),
                startComponent = { Box(Modifier.size(16.dp).background(Color(0xFF3574F0))) },
                endComponent = { Box(Modifier.size(12.dp).background(Color(0xFFDB3B4B))) },
            )
            GroupHeader("Advanced", Modifier.testTag("${prefix}off").fillMaxWidth(), enabled = false)
        }
    }

    @Composable
    override fun Content() {
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("") }
            IntUiTheme(isDark = true) { Block("dark_") }
        }
    }

    override fun reset() {}

    override fun observe(into: JsonObjectBuilder) {}
}
