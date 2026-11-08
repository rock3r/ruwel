package ring

import java.awt.Canvas
import java.awt.Color
import java.awt.Frame
import java.awt.GraphicsEnvironment
import java.awt.KeyboardFocusManager
import java.awt.event.FocusAdapter
import java.awt.event.FocusEvent
import kotlin.test.Test
import kotlin.test.assertSame
import kotlin.test.assertTrue
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import org.junit.jupiter.api.Assumptions.assumeFalse
import org.junit.jupiter.api.Tag

/**
 * Issue #88: the on-screen oracle must take the front back after a person switched to another app,
 * and keep the focus owner inside its window. This opens a real window and starts intruder apps
 * (Intruder.kt), so it runs only in `./gradlew onScreenTest`, and skips itself without a display.
 */
@Tag("on-screen")
class WindowFocusDriverTest {
    @Test
    fun activateTakesTheFrontBackFromAnotherAppAndKeepsTheFocusOwner() = runBlocking {
        assumeFalse(GraphicsEnvironment.isHeadless(), "needs a display")
        val screen = GraphicsEnvironment.getLocalGraphicsEnvironment().maximumWindowBounds
        // Stands in for Compose's canvas, which holds the AWT focus in the oracle window.
        val content = Canvas().apply { isFocusable = true; background = Color.WHITE }
        val losses = mutableListOf<Boolean>()
        content.addFocusListener(object : FocusAdapter() {
            override fun focusLost(e: FocusEvent) { synchronized(losses) { losses += e.isTemporary } }
        })
        val frame = Frame("ruwel focus driver test").apply {
            isUndecorated = true; isAlwaysOnTop = true
            setBounds(screen.x + 60, screen.maxY.toInt() - 140, 120, 80)
            add(content)
            isVisible = true
        }
        val driver = WindowFocusDriver(frame) { throw AssertionError(it) }
        val intruders = Intruders()
        try {
            driver.activate("start")
            content.requestFocusInWindow()
            awaitTrue("the content has the focus") { content.isFocusOwner }
            repeat(3) { round ->
                assertTrue(intruders.start(screen.centerX.toInt() - 20, screen.y + 40, 10_000, waitForFront = true),
                    "round $round: the intruder took the front")
                awaitTrue("round $round: the window is inactive") { !frame.isFocused }
                driver.activate("round $round")
                assertTrue(frame.isFocused, "round $round: the window is active again")
                assertSame(content, KeyboardFocusManager.getCurrentKeyboardFocusManager().focusOwner,
                    "round $round: the focus owner is the content again")
                intruders.stopAll()
            }
            val all = synchronized(losses) { losses.toList() }
            assertTrue(all.isNotEmpty(), "the content lost the focus while an intruder was in front")
            assertTrue(all.all { it }, "every focus loss was temporary, so Compose would keep its focus: $all")
        } finally {
            intruders.dispose()
            driver.dispose()
            frame.dispose()
        }
    }

    private suspend fun awaitTrue(what: String, done: () -> Boolean) {
        repeat(60) { if (done()) return; delay(50) }
        throw AssertionError(what)
    }
}
