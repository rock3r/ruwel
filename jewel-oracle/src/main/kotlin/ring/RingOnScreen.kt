// Opens the parity fixture in a real on-screen Jewel window, focuses OK so Jewel draws its
// focus ring, then captures the window's content as the display shows it (java.awt.Robot,
// full Retina resolution). Run once with the default renderer (Metal on macOS) and once with
// -Dskiko.renderApi=SOFTWARE as a control. Writes <out>/onscreen_<api>.png.
package ring

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.WindowPosition
import androidx.compose.ui.window.application
import androidx.compose.ui.window.rememberWindowState
import java.awt.Rectangle
import java.awt.Robot
import java.awt.image.BufferedImage
import java.io.File
import javax.imageio.ImageIO
import kotlinx.coroutines.delay
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.DefaultButton
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Text

fun main(args: Array<String>) {
    val out = File(args[0]).apply { mkdirs() }
    application {
        val state = rememberWindowState(position = WindowPosition(300.dp, 300.dp), size = DpSize(240.dp, 112.dp))
        Window(onCloseRequest = ::exitApplication, state = state, undecorated = true, alwaysOnTop = true, resizable = false, title = "ring-probe") {
            val okFocus = remember { FocusRequester() }
            IntUiTheme(isDark = false) {
                Column(Modifier.fillMaxSize().background(Color.White).padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        DefaultButton({}, Modifier.focusRequester(okFocus)) { Text("OK") }
                        OutlinedButton({}) { Text("Cancel") }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        DefaultButton({}, enabled = false) { Text("OK") }
                        OutlinedButton({}, enabled = false) { Text("Cancel") }
                    }
                }
            }
            LaunchedEffect(Unit) {
                window.toFront(); window.requestFocus()
                delay(800); okFocus.requestFocus(); delay(1500)
                val api = window.renderApi.toString()
                val p = window.contentPane.locationOnScreen
                val bounds = Rectangle(p.x, p.y, window.contentPane.width, window.contentPane.height)
                val shot = Robot().createMultiResolutionScreenCapture(bounds)
                val img = shot.resolutionVariants.maxByOrNull { it.getWidth(null) } as BufferedImage
                ImageIO.write(img, "png", File(out, "onscreen_${api.lowercase()}.png"))
                println("renderApi=$api size=${img.width}x${img.height} content=${bounds.width}x${bounds.height}")
                exitApplication()
            }
        }
    }
}
