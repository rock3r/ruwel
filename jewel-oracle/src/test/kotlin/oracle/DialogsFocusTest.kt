@file:OptIn(ExperimentalTestApi::class)

package oracle

import androidx.compose.ui.test.ExperimentalTestApi
import fixtures.DialogsFixture
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.serialization.json.*

class DialogsFocusTest {
    /**
     * The dialogs fixture clears the semantics of the content behind an open dialog (#668), so the
     * Open button that keeps the window's focus is in no semantics tree. The on-screen oracle still
     * sees it focused, so the headless run must report it as the focus the window keeps.
     */
    @Test
    fun theWindowKeepsTheOpenersFocusBehindTheDialog() {
        val sc = Json.parseToJsonElement(java.io.File(repoRoot(), "scenarios/dialogs/focus_and_escape.json").readText()).jsonObject
        val out = kotlin.io.path.createTempDirectory("dialogs").toFile()
        val popups = mutableListOf<JsonElement>()
        runScenario(DialogsFixture, sc["steps"]!!.jsonArray, out, popups)
        // Tab, then Space opens the dialog, Tab four times and Shift+Tab move in it, Escape closes it.
        assertEquals(listOf(0, 1, 1, 1, 1, 1, 1, 0), popups.map { it.jsonObject["open"]!!.jsonArray.size })
        val whileOpen = popups.filter { it.jsonObject["open"]!!.jsonArray.isNotEmpty() }
        assertEquals(List(6) { "dlg_open" }, whileOpen.map { it.jsonObject["window_focused"]?.jsonPrimitive?.contentOrNull })
    }
}
