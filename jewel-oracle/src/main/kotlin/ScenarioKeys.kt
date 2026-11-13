// The key names of parity scenarios: `{"op": "key", "name": N}` and the held-key steps. Each runner
// maps the same names: Main.kt (headless) with composeKey, ring/OnScreenOracle.kt with awtKey,
// rune-intui/src/tests.rs and scenarios/to_rune_script.py. ScenarioKeysTest checks that both
// Kotlin runners take every name, test_to_rune_script.py checks the script converter, and
// tests.rs checks that the four runners name the same keys.
//
// A letter, "A" to "Z", types its lower-case character, as a field needs (#239), or its capital
// while the step holds Shift. While it holds ⌘ or Control, a letter is a shortcut, such as ⌘A, and
// types nothing. Backspace is a key of its own. Every runner keeps the same rules.
package oracle

import androidx.compose.ui.input.key.Key
import java.awt.event.KeyEvent

/** Every key name a scenario step can use. */
val SCENARIO_KEY_NAMES = listOf("Tab", "Space", "Enter", "Left", "Right", "Up", "Down", "Home", "End", "PageUp", "PageDown", "Escape", "Backspace",
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z")

/** The letter a scenario key name names, "A" to "Z", or null. */
fun scenarioLetter(name: String): Char? = name.singleOrNull()?.takeIf { it in 'A'..'Z' }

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
    "Backspace" -> Key.Backspace
    else -> scenarioLetter(name)?.let { LETTER_KEYS[it - 'A'] } ?: error("key $name")
}

private val LETTER_KEYS = listOf(Key.A, Key.B, Key.C, Key.D, Key.E, Key.F, Key.G, Key.H, Key.I, Key.J, Key.K, Key.L, Key.M, Key.N,
    Key.O, Key.P, Key.Q, Key.R, Key.S, Key.T, Key.U, Key.V, Key.W, Key.X, Key.Y, Key.Z)

/**
 * The character a letter types with the modifier keys [mods] held: none with ⌘ or Control, the
 * capital with Shift, and the lower-case letter otherwise.
 */
fun letterChar(letter: Char, mods: StepMods): Char? = when {
    mods.meta || mods.ctrl -> null
    mods.shift -> letter.uppercaseChar()
    else -> letter.lowercaseChar()
}

/**
 * The AWT key code of a scenario key name, and the character its KEY_TYPED event carries, as a
 * real keyboard sends them to the on-screen runner with [mods] held. A key that types no character
 * has [KeyEvent.CHAR_UNDEFINED], and the runner sends no KEY_TYPED event for it.
 */
fun awtKey(name: String, mods: StepMods = StepMods()): Pair<Int, Char> = when (name) {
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
    // Backspace types the backspace character, as AWT on macOS sends it.
    "Backspace" -> KeyEvent.VK_BACK_SPACE to '\b'
    // A letter types its character (letterChar); with ⌘ or Ctrl (⌘A, Ctrl+A) it types none.
    else -> scenarioLetter(name)?.let { (KeyEvent.VK_A + (it - 'A')) to (letterChar(it, mods) ?: KeyEvent.CHAR_UNDEFINED) }
        ?: error("key $name")
}
