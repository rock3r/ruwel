package oracle

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

class ClickButtonTest {
    private fun step(json: String) = Json.parseToJsonElement(json).jsonObject

    @Test
    fun aClickWithoutAButtonUsesThePrimaryOne() {
        assertEquals(ClickButton.Primary, clickButton(step("""{"op": "click", "at": [1, 2]}""")))
        assertEquals(ClickButton.Primary, clickButton(step("""{"op": "down", "at": [1, 2]}""")))
    }

    @Test
    fun aClickNamesItsButton() {
        assertEquals(ClickButton.Middle, clickButton(step("""{"op": "click", "key": "k", "button": "middle"}""")))
        assertEquals(ClickButton.Primary, clickButton(step("""{"op": "click", "key": "k", "button": "primary"}""")))
    }

    @Test
    fun anUnknownButtonOrAButtonOnAnotherStepFails() {
        assertFailsWith<IllegalStateException> { clickButton(step("""{"op": "click", "key": "k", "button": "back"}""")) }
        assertFailsWith<IllegalArgumentException> { clickButton(step("""{"op": "down", "key": "k", "button": "middle"}""")) }
    }
}
