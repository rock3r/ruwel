// Title bar: Jewel's decorated-window title bar (Int UI standalone, light theme with its dark
// header), with a project-colour gradient and a centred title. It follows window activation.
// Rune side: rune-intui/parity/src/fixtures/title_bar.rs. Scenarios: scenarios/title_bar/.
package fixtures

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.foundation.theme.LocalContentColor
import org.jetbrains.jewel.foundation.theme.OverrideDarkMode
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.intui.standalone.theme.default
import org.jetbrains.jewel.intui.standalone.theme.lightThemeDefinition
import org.jetbrains.jewel.intui.window.decoratedWindow
import org.jetbrains.jewel.ui.ComponentStyling
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.styling.LocalDefaultDropdownStyle
import org.jetbrains.jewel.ui.component.styling.LocalIconButtonStyle
import org.jetbrains.jewel.ui.util.isDark
import org.jetbrains.jewel.window.DecoratedWindowState
import org.jetbrains.jewel.window.styling.LocalTitleBarStyle
import org.jetbrains.jewel.window.styling.TitleBarStyle

/** The project colour in the middle of the gradient. The Rune fixture uses the same value. */
val PROJECT_COLOR = Color(0xFF654B40)

object TitleBarFixture : Fixture {
    override val name = "title_bar"
    override val width = 400
    override val height = 80

    override val scenes = listOf(Scene("normal"))

    @Composable
    override fun Content() {
        // How a standalone app with a decorated window sets up its styling (as StylingDump.kt does).
        IntUiTheme(theme = JewelTheme.lightThemeDefinition(), styling = ComponentStyling.default().decoratedWindow()) {
            Column(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground)) {
                JewelTitleBar(LocalTitleBarStyle.current, PROJECT_COLOR) {
                    Text("Ruwel", Modifier.align(Alignment.Center).testTag("tb_title"))
                }
            }
        }
    }

    override fun reset() {}

    override fun observe(into: JsonObjectBuilder) {}
}

/**
 * The drawing of Jewel's `TitleBarImpl` (jewel-decorated-window 0.42, `window/TitleBar.kt`,
 * lines 101-158), with the window activation read from [LocalWindowInfo].
 *
 * Jewel's own `TitleBar` cannot run in a fixture. It is an extension on `DecoratedWindowScope`,
 * which needs a real `ComposeWindow`: the headless oracle has none, and on macOS `TitleBar` also
 * sets up the JetBrains Runtime's custom title bar on that window. So this copies only the part
 * that draws, and calls Jewel's own code for every value that window activation changes:
 * `TitleBarColors.backgroundFor` for the background, `Color.isDark` and `OverrideDarkMode` for the
 * content. A `DecoratedWindow` reads its activation from `window.isActive`. The oracle's
 * `isWindowFocused` is the same for a frame: the headless runner sets it for a `window` step, and on
 * screen Compose reads it from the window's focus (`ComposeContainer.onWindowFocusChanged`).
 *
 * Not covered: the JetBrains Runtime title bar integration on macOS (`TitleBar.MacOS.kt`), the
 * Linux and Windows title bars with their window control buttons (`TitleBar.Linux.kt`,
 * `TitleBar.Windows.kt`), and `TitleBarMeasurePolicy`, which places content around the window
 * controls. See docs/STATE.md.
 */
@Composable
fun JewelTitleBar(style: TitleBarStyle, gradientStartColor: Color, key: String = "title_bar", content: @Composable BoxScope.() -> Unit) {
    val state = DecoratedWindowState.of(active = LocalWindowInfo.current.isWindowFocused)
    val background by style.colors.backgroundFor(state)
    val density = LocalDensity.current
    val backgroundBrush =
        remember(background, gradientStartColor) {
            with(density) {
                Brush.horizontalGradient(
                    0.0f to background,
                    0.5f to gradientStartColor,
                    1.0f to background,
                    startX = style.metrics.gradientStartX.toPx(),
                    endX = style.metrics.gradientEndX.toPx(),
                )
            }
        }
    Box(Modifier.testTag(key).background(backgroundBrush)
        .height(style.metrics.height).fillMaxWidth()) {
        CompositionLocalProvider(
            LocalContentColor provides style.colors.content,
            LocalIconButtonStyle provides style.iconButtonStyle,
            LocalDefaultDropdownStyle provides style.dropdownStyle,
        ) {
            OverrideDarkMode(background.isDark()) { content() }
        }
    }
    Spacer(Modifier.height(1.dp).fillMaxWidth().background(style.colors.border))
}
