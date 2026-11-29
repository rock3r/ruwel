// Findings "Title bar icon buttons swap the hovered and pressed backgrounds" (35) and "Dark title
// bar icon buttons use the light palette" (36). Jewel's TitleBar gives its content
// `LocalIconButtonStyle provides style.iconButtonStyle` (TitleBar.kt), and its Linux pane buttons
// use `style.paneButtonStyle` and `style.paneCloseButtonStyle` (TitleBar.Linux.kt). A real TitleBar
// needs a DecoratedWindow, so the test draws Jewel's IconButton with those same styles, hovers it and
// presses it, and reads the pixel in its middle.
@file:OptIn(ExperimentalTestApi::class)

package findings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.unit.dp
import kotlin.test.Test
import kotlin.test.assertEquals
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.intui.window.styling.dark
import org.jetbrains.jewel.intui.window.styling.lightWithLightHeader
import org.jetbrains.jewel.ui.component.IconButton
import org.jetbrains.jewel.ui.component.styling.IconButtonStyle
import org.jetbrains.jewel.window.styling.TitleBarStyle

class TitleBarFindingsTest {
    /** The middle pixel of a 24 dp IconButton with [style]: at rest, hovered and pressed. */
    private fun states(isDark: Boolean, style: @Composable () -> IconButtonStyle): List<String> {
        val out = mutableListOf<String>()
        runSkikoComposeUiTest(size = androidx.compose.ui.geometry.Size(40f, 40f)) {
            setContent {
                IntUiTheme(isDark = isDark) {
                    Box(Modifier.fillMaxSize().background(Color.Magenta)) {
                        IconButton(onClick = {}, modifier = Modifier.size(24.dp), style = style()) {}
                    }
                }
            }
            fun pixel(): String { waitForIdle(); return onRoot().captureToImage().toAwtImage().at(12, 12) }
            out += pixel()
            onRoot().performMouseInput { moveTo(Offset(12f, 12f)) }
            out += pixel()
            onRoot().performMouseInput { press() }
            out += pixel()
            onRoot().performMouseInput { release() }
        }
        return out
    }

    @Test
    fun hoveredAndPressedBackgroundsAreSwapped() = evidence("35-title-bar-swap.txt", "Finding: title bar icon buttons swap the hovered and pressed backgrounds") {
        line("Jewel's IconButton, 24 dp, with the styles TitleBarStyle.lightWithLightHeader() gives a title bar. Magenta behind it.")
        line("The middle pixel at rest, with the pointer over it, and with the mouse button pressed:")
        val icon = states(false) { TitleBarStyle.lightWithLightHeader().iconButtonStyle }
        val close = states(false) { TitleBarStyle.lightWithLightHeader().paneCloseButtonStyle }
        line("iconButtonStyle:       rest ${icon[0]}, hovered ${icon[1]}, pressed ${icon[2]}")
        line("  TitleBarColors: iconButtonHoveredBackground #EBECF0, iconButtonPressedBackground #DFE1E5")
        line("paneCloseButtonStyle:  rest ${close[0]}, hovered ${close[1]}, pressed ${close[2]}")
        line("  TitleBarColors: titlePaneCloseButtonHoveredBackground #E81123, titlePaneCloseButtonPressedBackground #F1707A")
        assertEquals(listOf("#FFFF00FF", "#FFDFE1E5", "#FFEBECF0"), icon, "a hovered icon button draws the pressed colour, and a pressed one the hovered colour")
        assertEquals(listOf("#FFFF00FF", "#FFF1707A", "#FFE81123"), close, "the close button has the same swap")
        line()
        line("Result: hovered draws the pressed colour and pressed draws the hovered colour, for the icon buttons and the close button.")
    }

    @Test
    fun darkIconButtonsUseTheLightPalette() = evidence("36-dark-title-bar.txt", "Finding: dark title bar icon buttons use the light palette") {
        line("Jewel's IconButton, 24 dp, with TitleBarStyle.dark().iconButtonStyle, in the dark IntUiTheme. Magenta behind it.")
        val icon = states(true) { TitleBarStyle.dark().iconButtonStyle }
        line("iconButtonStyle: rest ${icon[0]}, hovered ${icon[1]}, pressed ${icon[2]}")
        line("IntUiLightTheme.colors.gray(3) is #383A42; IntUiDarkTheme.colors.gray(3) is #393B40.")
        assertEquals(listOf("#FFFF00FF", "#FF383A42", "#FF383A42"), icon, "hovered and pressed draw the light palette's gray(3)")
        line()
        line("Result: a dark title bar's icon button draws #383A42, the light palette's gray 3, not the dark palette's #393B40.")
    }
}
