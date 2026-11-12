// The key names of parity scenarios: `{"op": "key", "name": N}` and the held-key steps. Each runner
// maps the same names: Main.kt (headless) with composeKey, ring/OnScreenOracle.kt with awtKey,
// rune-intui/src/tests.rs and scenarios/to_rune_script.py. ScenarioKeysTest checks that both
// Kotlin runners take every name, and test_to_rune_script.py checks the script converter.
package oracle

import androidx.compose.ui.input.key.Key
import java.awt.event.KeyEvent

/** Every key name a scenario step can use. */
val SCENARIO_KEY_NAMES = listOf("Tab", "Space", "Enter", "Left", "Right", "Up", "Down", "Home", "End", "PageUp", "PageDown", "Escape", "A")

/** The Compose key of a scenario key name, for the headless runner. */
fun composeKey(name: String): Key = when (name) {
    "Tab" -> Key.Tab
    "Space" -> Key.Spacebar
    "Enter" -> Key.Enter
    "Left" -> Key.DirectionLeft
    "Right" -> Key.DirectionRight
    "Up" -> Key.DirectionUp
    "Down" -> Key.DirectionDown
    "Home" -> Key.MoveHome
    "End" -> Key.MoveEnd
    "PageUp" -> Key.PageUp
    "PageDown" -> Key.PageDown
    "Escape" -> Key.Escape
    "A" -> Key.A
    else -> error("key $name")
}

/**
 * The AWT key code of a scenario key name, and the character its KEY_TYPED event carries, as a
 * real keyboard sends them to the on-screen runner. A key that types no character has
 * [KeyEvent.CHAR_UNDEFINED], and the runner sends no KEY_TYPED event for it.
 */
fun awtKey(name: String): Pair<Int, Char> = when (name) {
    "Tab" -> KeyEvent.VK_TAB to '\t'
    "Space" -> KeyEvent.VK_SPACE to ' '
    "Enter" -> KeyEvent.VK_ENTER to '\n'
    // The arrows and the paging keys type no character, so they send no KEY_TYPED event.
    "Left" -> KeyEvent.VK_LEFT to KeyEvent.CHAR_UNDEFINED
    "Right" -> KeyEvent.VK_RIGHT to KeyEvent.CHAR_UNDEFINED
    "Up" -> KeyEvent.VK_UP to KeyEvent.CHAR_UNDEFINED
    "Down" -> KeyEvent.VK_DOWN to KeyEvent.CHAR_UNDEFINED
    "Home" -> KeyEvent.VK_HOME to KeyEvent.CHAR_UNDEFINED
    "End" -> KeyEvent.VK_END to KeyEvent.CHAR_UNDEFINED
    "PageUp" -> KeyEvent.VK_PAGE_UP to KeyEvent.CHAR_UNDEFINED
    "PageDown" -> KeyEvent.VK_PAGE_DOWN to KeyEvent.CHAR_UNDEFINED
    // Escape types the escape character: AWT on macOS sends KEY_TYPED '\u001b' for a real Escape.
    "Escape" -> KeyEvent.VK_ESCAPE to '\u001b'
    // A letter for Ctrl+A or ⌘A. It types no character, as a letter with ⌘ or Ctrl doesn't.
    "A" -> KeyEvent.VK_A to KeyEvent.CHAR_UNDEFINED
    else -> error("key $name")
}
