@file:OptIn(ExperimentalTestApi::class)

package fixtures

import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.test.*
import kotlin.test.Test
import kotlin.test.assertEquals
import oracle.SCALE
import oracle.WindowFocus
import oracle.runComposeTest
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.intui.standalone.theme.default
import org.jetbrains.jewel.intui.standalone.theme.lightThemeDefinition
import org.jetbrains.jewel.intui.window.decoratedWindow
import org.jetbrains.jewel.ui.ComponentStyling
import org.jetbrains.jewel.window.styling.LocalTitleBarStyle
import org.jetbrains.jewel.window.styling.TitleBarColors

/**
 * The title bar fixture follows window activation through Jewel's own `backgroundFor`: the right
 * end of the bar, where the gradient has ended, is `background` in a focused window and
 * `inactiveBackground` otherwise. The border under the bar stays the same.
 */
class TitleBarFixtureTest {
    private lateinit var colors: TitleBarColors

    private fun pixels(focused: Boolean): Pair<Int, Int> {
        var bar = 0
        var border = 0
        runComposeTest(TitleBarFixture) {
            setContent {
                // The fixture's styling, read for the expected colours.
                IntUiTheme(theme = JewelTheme.lightThemeDefinition(), styling = ComponentStyling.default().decoratedWindow()) {
                    colors = LocalTitleBarStyle.current.colors
                }
                WindowFocus(focused) { TitleBarFixture.Content() }
            }
            waitForIdle()
            val img = onRoot().captureToImage().toAwtImage()
            bar = img.getRGB(img.width - 1, (10 * SCALE).toInt())
            border = img.getRGB(10, (40 * SCALE).toInt())
        }
        return bar to border
    }

    @Test
    fun theBarTakesTheInactiveBackgroundInAnInactiveWindow() {
        val (activeBar, activeBorder) = pixels(focused = true)
        val (inactiveBar, inactiveBorder) = pixels(focused = false)
        assertEquals(hex(colors.background.toArgb()), hex(activeBar))
        assertEquals(hex(colors.inactiveBackground.toArgb()), hex(inactiveBar))
        assertEquals(hex(colors.border.toArgb()), hex(activeBorder))
        assertEquals(hex(activeBorder), hex(inactiveBorder))
    }

    private fun hex(argb: Int) = "#%08X".format(argb)
}
