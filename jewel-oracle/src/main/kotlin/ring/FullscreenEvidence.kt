// On-screen evidence for the macOS full-screen controls entry in docs/JEWEL_FINDINGS.md. Opens a
// Jewel DecoratedWindow whose TitleBar uses Modifier.newFullscreenControls(), enters full screen,
// switches from the light to the dark theme, and captures only the window's own title bar:
// before the switch, 0.3 s and 1 s after it with the pointer away, and after the pointer has passed
// over the window buttons. It logs every MacPlatformServices.updateColors call and the value of the
// JBR property apple.awt.newFullScreenControls.background at each capture.
// This run takes focus and a full-screen Space: run it only with the desktop owner's OK.
//
// Usage: ./gradlew fullscreenEvidence -Pout=<dir> -PfocusTests=yes   (on the JetBrains Runtime)
package ring

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.WindowPlacement
import androidx.compose.ui.window.WindowPosition
import androidx.compose.ui.window.application
import androidx.compose.ui.window.rememberWindowState
import java.awt.MouseInfo
import java.awt.Rectangle
import java.awt.Robot
import java.awt.Window
import java.awt.image.BufferedImage
import java.io.File
import javax.imageio.ImageIO
import kotlinx.coroutines.delay
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.intui.standalone.theme.darkThemeDefinition
import org.jetbrains.jewel.intui.standalone.theme.default
import org.jetbrains.jewel.intui.standalone.theme.lightThemeDefinition
import org.jetbrains.jewel.intui.standalone.window.macos.LocalMacPlatformServices
import org.jetbrains.jewel.intui.standalone.window.macos.MacPlatformServices
import org.jetbrains.jewel.intui.window.decoratedWindow
import org.jetbrains.jewel.intui.window.styling.dark
import org.jetbrains.jewel.intui.window.styling.light
import org.jetbrains.jewel.ui.ComponentStyling
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.window.DecoratedWindow
import org.jetbrains.jewel.window.TitleBar
import org.jetbrains.jewel.window.newFullscreenControls
import org.jetbrains.jewel.window.styling.TitleBarStyle

private val t0 = System.nanoTime()
private fun now() = "%7.3f s".format((System.nanoTime() - t0) / 1e9)

fun main(args: Array<String>) {
    val out = File(args[0]).apply { mkdirs() }
    val log = StringBuilder()
    fun note(s: String) { val l = "${now()}  $s"; println(l); log.appendLine(l) }
    fun prop() = System.getProperty("apple.awt.newFullScreenControls.background")?.toLong()?.let { "#%08X".format(it.toInt()) }

    application {
        var dark by remember { mutableStateOf(false) }
        val state = rememberWindowState(position = WindowPosition(200.dp, 200.dp), size = DpSize(480.dp, 240.dp))
        val styling = if (dark) ComponentStyling.default().decoratedWindow(titleBarStyle = TitleBarStyle.dark())
        else ComponentStyling.default().decoratedWindow(titleBarStyle = TitleBarStyle.light())
        IntUiTheme(theme = if (dark) JewelTheme.darkThemeDefinition() else JewelTheme.lightThemeDefinition(), styling = styling) {
            val real = LocalMacPlatformServices.current
            val logging = remember(real) {
                object : MacPlatformServices by real {
                    override fun updateColors(w: Window) { note("updateColors called; property ${prop()}"); real.updateColors(w) }
                }
            }
            CompositionLocalProvider(LocalMacPlatformServices provides logging) {
                DecoratedWindow(onCloseRequest = ::exitApplication, state = state, title = "fullscreen-evidence") {
                    TitleBar(Modifier.newFullscreenControls()) { Text("fullscreen-evidence") }
                    Box(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground))
                    LaunchedEffect(Unit) {
                        val robot = Robot()
                        val home = MouseInfo.getPointerInfo().location
                        fun barShot(name: String) {
                            val p = window.contentPane.locationOnScreen
                            // The left 240 dp of the 40 dp title bar: the three buttons and some bar.
                            val r = Rectangle(p.x, p.y, 240, 40)
                            val shot = robot.createMultiResolutionScreenCapture(r)
                            val img = shot.resolutionVariants.maxByOrNull { it.getWidth(null) } as BufferedImage
                            ImageIO.write(img, "png", File(out, "fullscreen_$name.png"))
                            val ptr = MouseInfo.getPointerInfo().location
                            note("capture $name; property ${prop()}; pointer (${ptr.x}, ${ptr.y}); bar origin (${p.x}, ${p.y})")
                        }
                        delay(1500)
                        note("entering full screen")
                        state.placement = WindowPlacement.Fullscreen
                        delay(4000)
                        val p = window.contentPane.locationOnScreen
                        // Keep the pointer away from the bar: park it in the middle of this window.
                        robot.mouseMove(p.x + window.contentPane.width / 2, p.y + window.contentPane.height / 2)
                        delay(500)
                        barShot("light_before")
                        note("switching to dark")
                        dark = true
                        delay(300); barShot("dark_0.3s")
                        delay(700); barShot("dark_1s")
                        delay(2000); barShot("dark_3s")
                        // Pass the pointer over the window buttons, then park it away again.
                        for (x in listOf(20, 40, 60)) { robot.mouseMove(p.x + x, p.y + 20); delay(250) }
                        robot.mouseMove(p.x + window.contentPane.width / 2, p.y + window.contentPane.height / 2)
                        delay(1000); barShot("dark_after_hover")
                        robot.mouseMove(home.x, home.y)
                        state.placement = WindowPlacement.Floating
                        delay(2000)
                        File(out, "fullscreen.txt").writeText(log.toString())
                        exitApplication()
                    }
                }
            }
        }
    }
}
