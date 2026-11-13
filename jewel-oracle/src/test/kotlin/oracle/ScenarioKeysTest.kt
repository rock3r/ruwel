package oracle

import java.awt.event.KeyEvent
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

/** Both Kotlin runners take every scenario key name (#233), with the events a real keyboard sends. */
class ScenarioKeysTest {
    @Test
    fun everyKeyNameMapsInTheHeadlessAndTheOnScreenRunner() {
        for (n in SCENARIO_KEY_NAMES) {
            composeKey(n)
            awtKey(n)
        }
        assertEquals(SCENARIO_KEY_NAMES.size, SCENARIO_KEY_NAMES.map(::composeKey).toSet().size, "two names share a Compose key")
        assertEquals(SCENARIO_KEY_NAMES.size, SCENARIO_KEY_NAMES.map { awtKey(it).first }.toSet().size, "two names share an AWT key")
    }

    @Test
    fun escapeIsAKeyOnBothSides() {
        assertEquals(androidx.compose.ui.input.key.Key.Escape, composeKey("Escape"))
        // A real Escape sends KEY_PRESSED, KEY_TYPED with the escape character, and KEY_RELEASED.
        assertEquals(KeyEvent.VK_ESCAPE to '\u001b', awtKey("Escape"))
    }

    @Test
    fun theArrowsAndThePagingKeysTypeNoCharacter() {
        val codes = mapOf("Left" to KeyEvent.VK_LEFT, "Right" to KeyEvent.VK_RIGHT, "Up" to KeyEvent.VK_UP, "Down" to KeyEvent.VK_DOWN,
            "Home" to KeyEvent.VK_HOME, "End" to KeyEvent.VK_END, "PageUp" to KeyEvent.VK_PAGE_UP, "PageDown" to KeyEvent.VK_PAGE_DOWN)
        for ((n, code) in codes) assertEquals(code to KeyEvent.CHAR_UNDEFINED, awtKey(n), n)
    }

    @Test
    fun anUnknownNameStopsBothRunners() {
        assertFailsWith<IllegalStateException> { composeKey("F13") }
        assertFailsWith<IllegalStateException> { awtKey("F13") }
    }

    @Test
    fun aLetterTypesItsLowerCaseCharacterUnlessItIsAShortcut() {
        assertEquals(androidx.compose.ui.input.key.Key.S, composeKey("S"))
        assertEquals(KeyEvent.VK_S to 's', awtKey("S"))
        assertEquals(KeyEvent.VK_Z to 'z', awtKey("Z"))
        // ⌘A and Ctrl+A select all, as before: with a shortcut a letter types nothing.
        assertEquals(KeyEvent.VK_A to KeyEvent.CHAR_UNDEFINED, awtKey("A", StepMods(meta = true)))
        assertEquals(KeyEvent.VK_S to KeyEvent.CHAR_UNDEFINED, awtKey("S", StepMods(meta = true)))
        assertEquals(KeyEvent.VK_S to KeyEvent.CHAR_UNDEFINED, awtKey("S", StepMods(ctrl = true)))
        // Shift types the capital.
        assertEquals(KeyEvent.VK_B to 'B', awtKey("B", StepMods(shift = true)))
        assertEquals(KeyEvent.VK_BACK_SPACE to '\b', awtKey("Backspace"))
        assertEquals(26, SCENARIO_KEY_NAMES.count { scenarioLetter(it) != null }, "every letter from A to Z")
        assertFailsWith<IllegalStateException> { composeKey("a") }
    }
}
