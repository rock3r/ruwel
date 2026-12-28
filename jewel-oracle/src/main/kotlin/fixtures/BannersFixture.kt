// Banners: Jewel's default banners (Int UI standalone), a light block and a dark block, each with an
// information banner with two link actions and a close icon action, a success and a warning banner
// without actions, and an error banner with one link action and a message that is too long for it (#965). Rune side:
// rune-intui/parity/src/fixtures/banners.rs. Scenarios: scenarios/banners/.
//
// Jewel's banner actions take no test tag, so the fixture gives them derived keys (#170).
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
import org.jetbrains.jewel.ui.component.DefaultErrorBanner
import org.jetbrains.jewel.ui.component.DefaultInformationBanner
import org.jetbrains.jewel.ui.component.DefaultSuccessBanner
import org.jetbrains.jewel.ui.component.DefaultWarningBanner
import org.jetbrains.jewel.ui.icons.AllIconsKeys

object BannersFixture : Fixture {
    override val name = "banners"
    override val width = 440
    override val height = 448

    override val scenes = listOf(Scene("normal"))

    // The banners' actions come from Jewel's DSL and take no test tag (#170).
    override val derivedKeys = listOf("", "dark_").flatMap { p ->
        listOf(
            oracle.DerivedKey("${p}info_resume", "${p}banner_info", "button", "Resume"),
            oracle.DerivedKey("${p}info_settings", "${p}banner_info", "button", "Settings"),
            oracle.DerivedKey("${p}info_close", "${p}banner_info", "button", "Close"),
            oracle.DerivedKey("${p}error_retry", "${p}banner_error", "button", "Retry"),
        )
    }

    // Activations of each block's actions: Resume, Settings, the close icon, and Retry.
    private var resumed by mutableStateOf(0)
    private var settings by mutableStateOf(0)
    private var closed by mutableStateOf(0)
    private var retried by mutableStateOf(0)

    @Composable
    private fun Block(prefix: String) {
        Column(
            Modifier.fillMaxWidth().height(224.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            DefaultInformationBanner(
                "Indexing is paused.",
                Modifier.testTag("${prefix}banner_info").fillMaxWidth(),
                linkActions = { action("Resume") { resumed++ }; action("Settings") { settings++ } },
                iconActions = { iconAction(AllIconsKeys.General.Close, "Close") { closed++ } },
            )
            DefaultSuccessBanner("The project was built.", Modifier.testTag("${prefix}banner_success").fillMaxWidth())
            DefaultWarningBanner("The SDK is out of date.", Modifier.testTag("${prefix}banner_warning").fillMaxWidth())
            DefaultErrorBanner(
                "The build failed, because three modules of the project do not compile with this version of the SDK.",
                Modifier.testTag("${prefix}banner_error").fillMaxWidth(),
                linkActions = { action("Retry") { retried++ } },
            )
        }
    }

    @Composable
    override fun Content() {
        remember { reset() }
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Block("") }
            IntUiTheme(isDark = true) { Block("dark_") }
        }
    }

    override fun reset() { resumed = 0; settings = 0; closed = 0; retried = 0 }

    override fun observe(into: JsonObjectBuilder) {
        into.put("resumed", resumed)
        into.put("settings", settings)
        into.put("closed", closed)
        into.put("retried", retried)
    }
}
