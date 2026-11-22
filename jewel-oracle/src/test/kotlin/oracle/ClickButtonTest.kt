package oracle

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

class ClickButtonTest {
    private fun step(json: String) = Json.parseToJsonElement(json).jsonObject
    private fun steps(json: String) = Json.parseToJsonElement(json).jsonArray

    @Test
    fun aClickWithoutAButtonUsesThePrimaryOne() {
        assertEquals(ClickButton.Primary, clickButton(step("""{"op": "click", "at": [1, 2]}""")))
        assertEquals(ClickButton.Primary, clickButton(step("""{"op": "down", "at": [1, 2]}""")))
    }

    @Test
    fun aClickDownOrUpNamesItsButton() {
        assertEquals(ClickButton.Middle, clickButton(step("""{"op": "click", "key": "k", "button": "middle"}""")))
        assertEquals(ClickButton.Primary, clickButton(step("""{"op": "click", "key": "k", "button": "primary"}""")))
        assertEquals(ClickButton.Secondary, clickButton(step("""{"op": "click", "key": "k", "button": "secondary"}""")))
        assertEquals(ClickButton.Secondary, clickButton(step("""{"op": "down", "key": "k", "button": "secondary"}""")))
        assertEquals(ClickButton.Middle, clickButton(step("""{"op": "up", "key": "k", "button": "middle"}""")))
    }

    @Test
    fun aCtrlClickIsASecondaryClickOnMacOsOnly() {
        val ctrl = step("""{"op": "click", "key": "k", "mods": ["shift", "ctrl"]}""")
        assertEquals(ClickButton.Secondary, clickButton(ctrl, mac = true))
        assertEquals(ClickButton.Primary, clickButton(ctrl, mac = false))
        assertEquals(ClickButton.Primary, clickButton(step("""{"op": "click", "key": "k", "mods": ["meta"]}"""), mac = true))
        assertEquals(ClickButton.Middle, clickButton(step("""{"op": "click", "key": "k", "button": "middle", "mods": ["ctrl"]}"""), mac = true))
    }

    @Test
    fun anUnknownButtonOrAButtonOnAnotherStepFails() {
        assertFailsWith<IllegalStateException> { clickButton(step("""{"op": "click", "key": "k", "button": "back"}""")) }
        assertFailsWith<IllegalArgumentException> { clickButton(step("""{"op": "move", "key": "k", "button": "middle"}""")) }
    }

    @Test
    fun anUpLetsGoOfTheButtonItsDownHeld() {
        checkHeldButtons(steps("""[{"op": "down", "at": [1, 2], "button": "secondary"}, {"op": "up", "at": [1, 2], "button": "secondary"}]"""))
        checkHeldButtons(steps("""[{"op": "down", "at": [1, 2]}, {"op": "up", "at": [1, 2]}]"""))
        assertFailsWith<IllegalArgumentException> {
            checkHeldButtons(steps("""[{"op": "down", "at": [1, 2], "button": "secondary"}, {"op": "up", "at": [1, 2]}]"""))
        }
    }
}
