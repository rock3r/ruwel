// Links: Jewel's ExternalLink and Link (Int UI standalone), a light block and a dark block, each with an
// external link, a link and a disabled external link. Rune side: rune-intui/parity/src/fixtures/links.rs.
// Scenarios: scenarios/links/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.ExternalLink
import org.jetbrains.jewel.ui.component.Link

object LinksFixture : Fixture {
    override val name = "links"
    override val width = 320
    override val height = 96

    override val scenes = listOf(
        Scene("normal"),
        Scene("xl_hovered", "xl"),
        Scene("xl_pressed", "xl", press = true),
        Scene("lnk_hovered", "lnk"),
        Scene("dark_xl_hovered", "dark_xl"),
        Scene("dark_xl_pressed", "dark_xl", press = true),
    )

    override val states = ControlStates()

    // Each block's external link and link count their activations. The disabled link counts nothing.
    private var opened by mutableStateOf(0)
    private var clicked by mutableStateOf(0)

    @Composable
    private fun Block(prefix: String) {
        Row(
            Modifier.fillMaxWidth().height(48.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            ExternalLink("Docs", { opened++ }, Modifier.testTag("${prefix}xl"), interactionSource = states.source("${prefix}xl"))
            Link("Website", { clicked++ }, Modifier.testTag("${prefix}lnk"), interactionSource = states.source("${prefix}lnk"))
            ExternalLink("Offline", {}, Modifier.testTag("${prefix}xl_off"), enabled = false,
                interactionSource = states.source("${prefix}xl_off"))
        }
    }

    @Composable
    override fun Content() {
        // Each oracle window composes the fixture afresh, but this object lives across windows, so every
        // composition starts from the initial values, as the Rune side does (see RadiosFixture).
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("") }
            IntUiTheme(isDark = true) { Block("dark_") }
        }
    }

    override fun reset() { opened = 0; clicked = 0 }

    override fun observe(into: JsonObjectBuilder) {
        into.put("opened", opened)
        into.put("clicked", clicked)
    }
}
