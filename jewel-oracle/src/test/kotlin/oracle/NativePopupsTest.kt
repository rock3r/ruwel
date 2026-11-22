@file:OptIn(ExperimentalTestApi::class)

package oracle

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Link
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.PopupContainer
import org.jetbrains.jewel.ui.component.Text

/** Native popups (#388): the flag, and how the headless oracle places a popup as the native one. */
class NativePopupsTest {
    /** The build sets the flag for every test JVM, as for every oracle JVM. */
    @Test
    fun jewelDrawsItsPopupsInNativeWindows() {
        assertTrue(nativePopupsOn())
        requireNativePopups()
        assertEquals("native", popupsRecord("x")["mode"].toString().trim('"'))
        assertEquals("native", popupWindowKind())
        assertEquals(0f, PopupSpec("p", anchor = "a", shadow = 12f).drawnShadow(), "Jewel draws no in-content shadow around a native popup")
    }

    /** The provider sees the anchor on the virtual screen and the screen's size, and its answer comes back relative to the window. */
    @Test
    fun theVirtualScreenSurroundsTheWindow() {
        var seen: Pair<IntRect, IntSize>? = null
        val inner = object : PopupPositionProvider {
            override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize): IntOffset {
                seen = anchorBounds to windowSize
                // Below the anchor, kept on the screen.
                return IntOffset(anchorBounds.left, minOf(anchorBounds.bottom, windowSize.height - popupContentSize.height))
            }
        }
        val p = OnVirtualScreen(inner, 100, IntSize(200, 200)).calculatePosition(IntRect(10, 180, 50, 190), IntSize(999, 999), LayoutDirection.Ltr, IntSize(40, 60))
        assertEquals(IntRect(110, 280, 150, 290) to IntSize(400, 400), seen)
        // In the window alone, the popup would move up to 140 to stay inside; on the screen it stays below its anchor.
        assertEquals(IntOffset(10, 190), p)
    }

    @Test
    fun theStandInPopupIsNotClippedAndLetsThePointerThrough() {
        val focusable = asNative(PopupProperties(focusable = true))
        assertFalse(focusable.clippingEnabled)
        @OptIn(androidx.compose.ui.ExperimentalComposeUiApi::class)
        assertFalse(focusable.consumePointerInputOutside)
        assertTrue(focusable.focusable)
        // A focusable popup is dismissed after the click, by OutsideReleases, not by Compose on the press.
        assertFalse(focusable.dismissOnClickOutside)
        // A popup that is not focusable is dismissed on the press, as JDialogRenderer does.
        assertTrue(asNative(PopupProperties(focusable = false)).dismissOnClickOutside)
        assertFalse(asNative(PopupProperties(focusable = true, dismissOnClickOutside = false)).dismissOnClickOutside)
    }

    @Test
    fun aReleaseDismissesOnlyAfterAPressSeenWhileOpen() {
        // As Jewel 0.43's PopupOutsidePressTracker: the right press that opened a context menu came
        // before the menu listened, so its release does not close the menu.
        val releases = OutsideReleases()
        releases.pressed(2)
        var dismissed = 0
        releases.add { dismissed++ }
        releases.released(2)
        assertEquals(0, dismissed)
        // A press of another button does not count for this one.
        releases.pressed(0)
        releases.released(2)
        assertEquals(0, dismissed)
        // A click outside while the popup is open dismisses it, once.
        releases.released(0)
        assertEquals(1, dismissed)
        releases.released(0)
        assertEquals(1, dismissed)
    }

    @Test
    fun aClickInAMenuReachesItsSubmenusOnly() {
        // JDialogRenderer: a click in a window of a popup's owner chain is outside that popup. A
        // click in the main window reaches the menu and its submenu; one in the menu, the submenu only.
        val window = OutsideReleases()
        val dismissed = mutableListOf<String>()
        window.add { dismissed += "menu" }
        val menu = window.child()
        menu.add { dismissed += "submenu" }
        menu.pressed(0); menu.released(0)
        assertEquals(listOf("submenu"), dismissed)
        window.pressed(0); window.released(0)
        assertEquals(listOf("submenu", "menu", "submenu"), dismissed)
    }

    @Test
    fun aNativePopupStartsInTheKeyboardMode() {
        // Its own ComposePanel starts in the Keyboard mode, whatever the main window's mode is.
        val mode = PopupInputMode()
        assertEquals(androidx.compose.ui.input.InputMode.Keyboard, mode.inputMode)
        mode.requestInputMode(androidx.compose.ui.input.InputMode.Touch)
        assertEquals(androidx.compose.ui.input.InputMode.Touch, mode.inputMode)
    }

    private fun test(block: suspend SkikoComposeUiTest.() -> Unit) =
        runSkikoComposeUiTest(size = androidx.compose.ui.geometry.Size(400f, 200f), density = Density(SCALE), block = block)

    /**
     * A button near the window's bottom edge, with a Jewel popup below it. In the window, Compose
     * would push the popup up to keep it inside; the native popup reaches past the window's edge.
     */
    private fun ComposeUiTest.nearTheBottom(open: () -> Boolean, onOpen: () -> Unit, onDismiss: () -> Unit) = setContent {
        HeadlessPopups(200, 100) {
            IntUiTheme(isDark = false) {
                Box(Modifier.fillMaxSize().padding(top = 60.dp, start = 16.dp)) {
                    Box {
                        OutlinedButton(onOpen, Modifier.testTag("opener")) { Text("Open") }
                        if (open()) PopupContainer(onDismissRequest = { onDismiss() }, horizontalAlignment = Alignment.Start) {
                            Box(Modifier.testTag("menu_box").padding(8.dp)) { Link("First", {}, Modifier.testTag("first")) }
                        }
                    }
                }
            }
        }
    }

    @Test
    fun aPopupReachesPastTheWindowEdge() = test {
        nearTheBottom(open = { true }, onOpen = {}, onDismiss = {})
        waitForIdle()
        val window = 200f / SCALE
        val opener = onNodeWithTag("opener").fetchSemanticsNode().boundsInWindow
        val box = onNodeWithTag("menu_box", useUnmergedTree = true).fetchSemanticsNode().unclippedBoundsInWindow()
        assertTrue(box.top >= opener.bottom, "the popup stays below its anchor: $box, anchor $opener")
        assertTrue(box.bottom / SCALE > window, "the popup reaches past the window's bottom edge ($window dp): $box")
    }

    /**
     * A click on the button that opened a focusable popup reaches the button first, then closes the
     * popup, as JDialogRenderer dismisses after the release. Compose's in-window popup would close
     * on the press and keep the click from the button.
     */
    @Test
    fun aClickOutsideReachesTheWindowThenClosesThePopup() = test {
        var open by mutableStateOf(true)
        var clicks = 0
        val order = mutableListOf<String>()
        nearTheBottom(open = { open }, onOpen = { clicks++; order += "click" }, onDismiss = { order += "dismiss"; open = false })
        waitForIdle()
        onNodeWithTag("opener").performMouseInput { click(center) }
        waitForIdle()
        assertEquals(1, clicks)
        assertEquals(listOf("click", "dismiss"), order)
        assertFalse(open)
    }
}
