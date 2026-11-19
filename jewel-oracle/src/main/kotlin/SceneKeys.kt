// Headless key input that reaches the Compose scene as a desktop window's keys do (#233).
//
// On screen, Compose's window (ComposeSceneMediator) sends each AWT key event to the scene with
// ComposeScene.sendKeyEvent. The scene gives it to the focused layer, which is an open focusable
// popup, or else to the window's content. When nothing in the scene takes the event, the window
// offers it to its back navigation input, which turns an Escape key down into a "back" event.
// A popup listens for that event and closes (Popup's dismissOnBackPress).
//
// Compose's test input (performKeyInput) reaches the scene's input handler too, but it drops the
// result of each event, and a test has no window that offers an event nobody took to back
// navigation. So Escape did not close a popup headless. SceneKeys sends every key through
// ComposeScene.sendKeyEvent, keeps its result, and offers an event nobody took to a back
// navigation input, as the window does.
//
// The timing is that of Compose's test input, so the observations of scenarios that do not use
// Escape stay the same: a key tap is down, 50 ms, up; a step's events go out without waiting for
// a frame; after them the test runs the tasks that are due. Pointer input stays with
// performMouseInput: it already enters the scene the way scene.sendPointerEvent does (both call
// the scene's one input handler), so popup layers get presses and an outside press is consumed.
@file:OptIn(ExperimentalTestApi::class, InternalComposeUiApi::class)

package oracle

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.InternalComposeUiApi
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.type
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SkikoComposeUiTest
import androidx.navigationevent.NavigationEventInput
import androidx.navigationevent.compose.LocalNavigationEventDispatcherOwner

/** How long a key tap holds the key down: Compose's test input holds it this long (`pressKey`). */
const val KEY_TAP_MS = 50L

/**
 * The back navigation input of a desktop window: an Escape key down that nothing in the scene
 * took is a completed "back" event. It is Compose's own `BackNavigationEventInput`, which is
 * internal to Compose.
 */
private class EscapeIsBack : NavigationEventInput() {
    fun onKeyEvent(event: KeyEvent): Boolean {
        if (event.type != KeyEventType.KeyDown || event.key != Key.Escape) return false
        dispatchOnBackCompleted()
        return true
    }
}

/** Sends a scenario's keys to the scene of [test], as a desktop window sends real keys. */
class SceneKeys(private val test: SkikoComposeUiTest) {
    private val down = mutableSetOf<Key>()
    private val back = EscapeIsBack()

    /**
     * [content] with the window's back navigation input added to the navigation dispatcher that
     * the content and its popups use. Wrap the test's content in it.
     */
    @Composable
    fun Window(content: @Composable () -> Unit) {
        val dispatcher = LocalNavigationEventDispatcherOwner.current?.navigationEventDispatcher
        DisposableEffect(dispatcher) {
            dispatcher?.addInput(back)
            onDispose { dispatcher?.removeInput(back) }
        }
        content()
    }

    /**
     * Sends the key events of [block], then runs the tasks that are due, as one call of Compose's
     * test input does. Like that call, it first waits until the test is idle.
     */
    fun send(block: SceneKeys.() -> Unit) {
        test.waitForIdle()
        block()
        test.mainClock.advanceTimeBy(0, ignoreFrameDuration = true)
    }

    fun keyDown(key: Key) {
        check(down.add(key)) { "$key is already down" }
        event(key, KeyEventType.KeyDown)
        typed(key)
    }

    fun keyUp(key: Key) {
        check(down.remove(key)) { "$key is not down" }
        event(key, KeyEventType.KeyUp)
    }

    /** A tap of [key]: down, [KEY_TAP_MS] later up. */
    fun tap(key: Key) {
        keyDown(key)
        pause(KEY_TAP_MS)
        keyUp(key)
    }

    /** A repeat of the held [key] at [at] on the test clock: another key down, as a keyboard sends. */
    fun repeat(key: Key, at: Long) {
        check(key in down) { "$key is not down, so it cannot repeat" }
        pause(at - test.mainClock.currentTime)
        event(key, KeyEventType.KeyDown)
        typed(key)
    }

    /** Moves the test clock on by [ms] without rounding to frames, as the test input does between events. */
    private fun pause(ms: Long) {
        if (ms > 0) test.mainClock.advanceTimeBy(ms, ignoreFrameDuration = true)
    }

    /**
     * Sends one key event, with the modifier keys that are down: a key event of a modifier key
     * carries its own new state, as AWT's does. Compose's test input sends no modifier flags; the
     * scene's input handler fills them in from the modifier keys it saw go down and up, which gives
     * the same flags as these. Setting them here keeps an event right on its own.
     */
    private fun event(key: Key, type: KeyEventType) = send(key, type, codePoint(key))

    /**
     * The KEY_TYPED event that follows a key down which types a character, as on screen: AWT sends
     * it between KEY_PRESSED and KEY_RELEASED, and Compose's window gives it to the scene as a key
     * event of type Unknown, with no key and the character (`toComposeEvent`). The on-screen runner
     * sends it too (`OnScreenOracle`). Without it, a list that Tab focuses selected its first row
     * headless and nothing on screen (#9): the typed Tab sets the list's anchor first.
     */
    private fun typed(key: Key) {
        val ch = codePoint(key)
        if (ch != 0) send(Key.Unknown, KeyEventType.Unknown, ch)
    }

    private fun send(key: Key, type: KeyEventType, codePoint: Int) {
        val event = KeyEvent(
            key = key, type = type, codePoint = codePoint,
            isCtrlPressed = Key.CtrlLeft in down || Key.CtrlRight in down,
            isMetaPressed = Key.MetaLeft in down || Key.MetaRight in down,
            isAltPressed = Key.AltLeft in down || Key.AltRight in down,
            isShiftPressed = Key.ShiftLeft in down || Key.ShiftRight in down,
        )
        if (!test.scene.sendKeyEvent(event)) back.onKeyEvent(event)
    }

    /**
     * The character a key types with the modifier keys that are down, as on screen: the one
     * `awtKey` gives the on-screen runner's KEY_PRESSED and KEY_TYPED events (a letter by
     * `letterChar`, #239), or none.
     */
    private fun codePoint(key: Key): Int {
        val name = SCENARIO_KEY_NAMES.firstOrNull { composeKey(it) == key } ?: return 0
        val mods = StepMods(
            shift = Key.ShiftLeft in down || Key.ShiftRight in down, ctrl = Key.CtrlLeft in down || Key.CtrlRight in down,
            meta = Key.MetaLeft in down || Key.MetaRight in down, alt = Key.AltLeft in down || Key.AltRight in down,
        )
        val ch = awtKey(name, mods).second
        return if (ch == java.awt.event.KeyEvent.CHAR_UNDEFINED) 0 else ch.code
    }
}
