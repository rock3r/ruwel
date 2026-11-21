@file:OptIn(androidx.compose.ui.ExperimentalComposeUiApi::class)

package oracle

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.onPointerEvent
import fixtures.Fixture
import fixtures.Scene
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

/** A timed fixture that counts the pointer's events, and the count its last composition drew. */
private object EventCountFixture : Fixture {
    override val name = "timed_event_test"
    override val scenes = listOf(Scene("normal"))
    override val timed = true
    var events by mutableStateOf(0)
    private var drawn = -1

    @Composable
    override fun Content() {
        val n = events
        SideEffect { drawn = n }
        Box(Modifier.fillMaxSize().onPointerEvent(PointerEventType.Enter) { events++ }.onPointerEvent(PointerEventType.Move) { events++ })
    }

    override fun reset() { events = 0; drawn = -1 }
    override fun observe(into: JsonObjectBuilder) { into.put("events", events); into.put("drawn", drawn) }
}

/**
 * #282: a timed fixture's pointer step shows what its input changed at its own end. Compose's mouse
 * input moves the clock a frame and then delivers the events, so without the step's second frame
 * the change would show only a step later.
 */
class TimedStepTest {
    @Test
    fun `a timed pointer step's change shows at its end`() {
        val out = kotlin.io.path.createTempDirectory("timed").toFile()
        val obs = runScenario(EventCountFixture, Json.parseToJsonElement("""[{"op": "clock", "ms": 0}, {"op": "move", "at": [10, 10]}, {"op": "move", "at": [20, 20]}, {"op": "window", "state": "inactive"}]""").jsonArray, out)
        val drawn = obs.map { it.jsonObject["drawn"]!!.jsonPrimitive.int }
        val events = obs.map { it.jsonObject["events"]!!.jsonPrimitive.int }
        // Since Compose 1.13 (with Jewel 0.43), the first move into the box delivers both an Enter and
        // a Move event. Compose 1.12 delivered the Enter alone, so the counts were 0, 1, 2, 2.
        assertEquals(listOf(0, 2, 3, 3), events)
        assertEquals(events, drawn, "each step's composition shows its own events")
    }
}
