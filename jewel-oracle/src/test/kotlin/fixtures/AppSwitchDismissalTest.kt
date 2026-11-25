package fixtures

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * The headless oracle's simulated app switch closes an open menu as Jewel's JDialogRenderer does on
 * a real one (#623): one `onDismissRequest` in Keyboard, and the menu is gone. Measured with real
 * focus changes on 2026-11-25: Jewel 0.43 does exactly that at the `window: inactive` step of
 * `popup_submenus/dismissal`.
 */
class AppSwitchDismissalTest {
    @Test
    fun anAppSwitchClosesTheMenuInKeyboard() {
        val steps = Json.parseToJsonElement(
            """[{"op": "click", "key": "file_button"}, {"op": "window", "state": "inactive"}]""").jsonArray
        val out = kotlin.io.path.createTempDirectory("app-switch").toFile()
        val obs = oracle.runScenario(PopupSubmenusFixture, steps, out, name = "app_switch")
        val opened = obs[0].jsonObject
        assertEquals("true", opened["menu_shown"]!!.jsonPrimitive.content, "the click opens the menu: $opened")
        val last = obs.last().jsonObject
        assertEquals("false", last["menu_shown"]!!.jsonPrimitive.content, "$last")
        assertEquals("1", last["dismissals"]!!.jsonPrimitive.content, "$last")
        assertEquals(listOf("Keyboard"), (last["modes"] as JsonArray).map { it.jsonPrimitive.content })
    }
}
