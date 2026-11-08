// A separate app that takes the focus from the on-screen oracle, as a person switching to another
// app does. The oracle starts it for a `{"op": "window", "state": "inactive"}` step
// (OnScreenOracle.kt, WindowFocusDriver) and stops it when the window is active again.
//
// It must be another process. AWT reports a focus move to another window of the same app as a
// permanent focus loss, and Compose then clears its focus (ComposeSceneMediator.focusLost). When
// the whole app is deactivated, AWT reports a temporary loss (DefaultKeyboardFocusManager,
// WINDOW_LOST_FOCUS), and Compose keeps its focus.
//
// Usage: FocusHelperKt <x> <y>. Shows a 48 pt window there, brings this app to the front, prints
// "focused" once its window has the focus, and exits when its standard input closes.
package ring

import java.awt.Color
import java.awt.Frame

fun main(args: Array<String>) {
    val frame = Frame("jewel-oracle focus helper").apply {
        isUndecorated = true; isAlwaysOnTop = true; background = Color.GRAY
        setBounds(args[0].toInt(), args[1].toInt(), 48, 48)
        isVisible = true
    }
    frame.toFront()
    frame.requestFocus()
    repeat(60) {
        if (frame.isFocused) { println("focused"); System.out.flush(); System.`in`.read(); kotlin.system.exitProcess(0) }
        Thread.sleep(50)
    }
    println("not focused")
    kotlin.system.exitProcess(1)
}
