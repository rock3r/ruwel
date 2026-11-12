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
}
