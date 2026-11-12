package oracle

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse

class StepModsTest {
    private fun step(json: String) = Json.parseToJsonElement(json).jsonObject

    @Test
    fun aStepWithoutModsHoldsNone() {
        assertFalse(stepMods(step("""{"op": "click", "at": [1, 2]}""")).any)
        assertFalse(stepMods(step("""{"op": "move", "at": [1, 2]}""")).any)
    }

    @Test
    fun aClickOrAKeyNamesItsModifiers() {
        assertEquals(StepMods(shift = true, meta = true), stepMods(step("""{"op": "click", "key": "k", "mods": ["shift", "meta"]}""")))
        assertEquals(StepMods(ctrl = true, alt = true), stepMods(step("""{"op": "key", "name": "A", "mods": ["ctrl", "alt"]}""")))
    }

    @Test
    fun anUnknownModifierOrModsOnAnotherStepFail() {
        assertFailsWith<IllegalArgumentException> { stepMods(step("""{"op": "click", "key": "k", "mods": ["cmd"]}""")) }
        assertFailsWith<IllegalArgumentException> { stepMods(step("""{"op": "down", "key": "k", "mods": ["shift"]}""")) }
    }
}
