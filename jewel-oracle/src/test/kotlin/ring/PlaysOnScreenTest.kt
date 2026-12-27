package ring

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject

class PlaysOnScreenTest {
    private fun plays(scenario: String) = playsOnScreen(Json.parseToJsonElement(scenario).jsonObject)

    @Test
    fun aScenarioWithASnapPlaysUnlessItSaysNo() {
        assertEquals(true, plays("""{"steps": [{"op": "wheel", "snap": "a"}]}"""))
        assertEquals(true, plays("""{"screen": true, "steps": [{"op": "wheel", "snap": "a"}]}"""))
        assertEquals(false, plays("""{"screen": false, "steps": [{"op": "wheel", "snap": "a"}]}"""))
        assertEquals(false, plays("""{"steps": [{"op": "wheel"}]}"""), "nothing to capture")
    }
}
