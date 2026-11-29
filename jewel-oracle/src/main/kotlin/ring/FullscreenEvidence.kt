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
import java.lang.foreign.Arena
import java.lang.foreign.FunctionDescriptor
import java.lang.foreign.Linker
import java.lang.foreign.SymbolLookup
import java.lang.foreign.ValueLayout.ADDRESS
import java.lang.foreign.ValueLayout.JAVA_BYTE
import java.lang.foreign.ValueLayout.JAVA_LONG
import androidx.compose.ui.awt.ComposeWindow
import javax.swing.SwingUtilities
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

// Variant for finding 20: mode "edt" calls Jewel's MacPlatformServices.updateColors (invokeLater, so the
// native call runs on the AWT EDT). Mode "main" makes the same native call, -[delegate updateColors],
// with performSelectorOnMainThread:withObject:waitUntilDone:NO, so it runs on the AppKit main thread,
// as IJPL's MacFullScreenControlsManager.updateColors does with Foundation.executeOnMainThread.
// The probe does not move the pointer in either mode.
private val linker = Linker.nativeLinker()
private val objc by lazy { SymbolLookup.libraryLookup("/usr/lib/libobjc.A.dylib", Arena.global()) }
private val msgSendAddr by lazy { objc.find("objc_msgSend").orElseThrow() }
private val selReg by lazy { linker.downcallHandle(objc.find("sel_registerName").orElseThrow(), FunctionDescriptor.of(JAVA_LONG, ADDRESS)) }
private val getClass by lazy { linker.downcallHandle(objc.find("objc_getClass").orElseThrow(), FunctionDescriptor.of(JAVA_LONG, ADDRESS)) }
private val send0 by lazy { linker.downcallHandle(msgSendAddr, FunctionDescriptor.of(JAVA_LONG, JAVA_LONG, JAVA_LONG)) }
private val send0b by lazy { linker.downcallHandle(msgSendAddr, FunctionDescriptor.of(JAVA_BYTE, JAVA_LONG, JAVA_LONG)) }
private val send1b by lazy { linker.downcallHandle(msgSendAddr, FunctionDescriptor.of(JAVA_BYTE, JAVA_LONG, JAVA_LONG, JAVA_LONG)) }
private val sendOnMain by lazy { linker.downcallHandle(msgSendAddr, FunctionDescriptor.ofVoid(JAVA_LONG, JAVA_LONG, JAVA_LONG, JAVA_LONG, JAVA_BYTE)) }
private fun cstr(s: String) = Arena.global().allocateFrom(s)
private fun sel(s: String): Long = selReg.invokeWithArguments(cstr(s)) as Long
private fun msg(id: Long, s: String): Long = send0.invokeWithArguments(id, sel(s)) as Long
private fun isMainThread(): Boolean = (send0b.invokeWithArguments(getClass.invokeWithArguments(cstr("NSThread")) as Long, sel("isMainThread")) as Byte) != 0.toByte()
private fun responds(id: Long, s: String): Boolean = (send1b.invokeWithArguments(id, sel("respondsToSelector:"), sel(s)) as Byte) != 0.toByte()
private fun performOnMain(id: Long, s: String) =
    sendOnMain.invokeWithArguments(id, sel("performSelectorOnMainThread:withObject:waitUntilDone:"), sel(s), 0L, 0.toByte())

fun main(args: Array<String>) {
    val out = File(args[0]).apply { mkdirs() }
    val mode = args.getOrElse(1) { "edt" }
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
                    override fun updateColors(w: Window) {
                        note("updateColors called (mode $mode); property ${prop()}")
                        if (mode == "main") SwingUtilities.invokeLater {
                            val win = (w as? ComposeWindow)?.windowHandle ?: 0L
                            if (win == 0L) { note("no NSWindow handle"); return@invokeLater }
                            val delegate = msg(win, "delegate")
                            val responds = responds(delegate, "updateColors")
                            note("main mode: caller isMainThread=${isMainThread()}; delegate responds=$responds")
                            if (responds) performOnMain(delegate, "updateColors")
                        } else {
                            SwingUtilities.invokeLater { note("edt mode: EDT isMainThread=${isMainThread()}") }
                            real.updateColors(w)
                        }
                    }
                }
            }
            CompositionLocalProvider(LocalMacPlatformServices provides logging) {
                DecoratedWindow(onCloseRequest = ::exitApplication, state = state, title = "fullscreen-evidence") {
                    TitleBar(Modifier.newFullscreenControls()) { Text("fullscreen-evidence") }
                    Box(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground))
                    LaunchedEffect(Unit) {
                        val robot = Robot()
                        fun barShot(name: String) {
                            val p = window.contentPane.locationOnScreen
                            // The left 240 dp of the 40 dp title bar: the three buttons and some bar.
                            val r = Rectangle(p.x, p.y, 240, 40)
                            val shot = robot.createMultiResolutionScreenCapture(r)
                            val img = shot.resolutionVariants.maxByOrNull { it.getWidth(null) } as BufferedImage
                            ImageIO.write(img, "png", File(out, "fullscreen_$name.png"))
                            val hist = HashMap<Int, Int>()
                            for (y in 0 until minOf(80, img.height)) for (x in 0 until minOf(160, img.width)) hist.merge(img.getRGB(x, y) and 0xFFFFFF, 1, Int::plus)
                            note("colours $name (left 160x80 px): " + hist.entries.sortedByDescending { it.value }.take(4).joinToString { "#%06X x%d".format(it.key, it.value) })
                            val ptr = MouseInfo.getPointerInfo().location
                            note("capture $name; property ${prop()}; pointer (${ptr.x}, ${ptr.y}); bar origin (${p.x}, ${p.y})")
                        }
                        delay(1500)
                        note("entering full screen")
                        state.placement = WindowPlacement.Fullscreen
                        delay(4000)
                        delay(500)
                        barShot("light_before")
                        note("switching to dark")
                        dark = true
                        delay(300); barShot("dark_0.3s")
                        delay(700); barShot("dark_1s")
                        delay(2000); barShot("dark_3s")
                        delay(3000); barShot("dark_6s")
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
