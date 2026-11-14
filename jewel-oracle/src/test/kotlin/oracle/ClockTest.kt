package oracle

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import fixtures.Fixture
import fixtures.IndeterminateProgressBarsFixture
import fixtures.Scene
import java.io.File
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse

/** A clocked fixture whose infinite transition counts its play time in ms, up to an hour. */
private object PlayTimeFixture : Fixture {
    override val name = "clock_test"
    override val scenes = listOf(Scene("normal"))
    override val clocked = true
    var playTime = -1f

    @Composable
    override fun Content() {
        val ms by rememberInfiniteTransition().animateFloat(0f, 3_600_000f, infiniteRepeatable(tween(3_600_000, easing = LinearEasing), RepeatMode.Restart))
        // Read in composition, so each frame recomposes with the new value.
        val now = ms
        SideEffect { playTime = now }
        Box(Modifier.fillMaxSize().testTag("box"))
    }

    override fun reset() { playTime = -1f }
    override fun observe(into: JsonObjectBuilder) { into.put("play_time", kotlinx.serialization.json.JsonPrimitive(playTime)) }
}

class ClockTest {
    private fun steps(json: String) = Json.parseToJsonElement(json).jsonArray

    @Test
    fun `a clock step takes whole frames of 16 ms`() {
        assertEquals(208L, clockMs(Json.parseToJsonElement("""{"op": "clock", "ms": 208}""").jsonObject))
        for (bad in listOf("""{"op": "clock", "ms": 20}""", """{"op": "clock", "ms": -16}""", """{"op": "clock"}""", """{"op": "clock", "ms": 1.5}""")) {
            assertFailsWith<IllegalArgumentException>(bad) { clockMs(Json.parseToJsonElement(bad).jsonObject) }
        }
    }

    @Test
    fun `only a clocked fixture takes clock steps, and it takes nothing else`() {
        checkClockSteps("f", true, steps("""[{"op": "clock", "ms": 0}, {"op": "clock", "ms": 16}]"""))
        checkClockSteps("f", false, steps("""[{"op": "move", "key": "a"}]"""))
        assertFailsWith<IllegalArgumentException> { checkClockSteps("f", false, steps("""[{"op": "clock", "ms": 16}]""")) }
        assertFailsWith<IllegalArgumentException> { checkClockSteps("f", true, steps("""[{"op": "clock", "ms": 0}, {"op": "move", "key": "a"}]""")) }
    }

    /** The play time after each step is the sum of the clock steps so far: the clock moves only with them. */
    @Test
    fun `an animation's play time is the sum of the clock steps`() {
        val out = kotlin.io.path.createTempDirectory("clock").toFile()
        val obs = runScenario(PlayTimeFixture, steps("""[{"op": "clock", "ms": 0}, {"op": "clock", "ms": 208}, {"op": "clock", "ms": 320}]"""), out)
        assertEquals(listOf(0f, 208f, 528f), obs.map { it.jsonObject["play_time"]!!.toString().toFloat() })
    }

    /** The indeterminate bars' snaps differ at different times, and the first one is the scene's frame. */
    @Test
    fun `a clock step moves the indeterminate bars`() {
        val out = kotlin.io.path.createTempDirectory("clock").toFile()
        runScenario(IndeterminateProgressBarsFixture, steps("""[{"op": "clock", "ms": 0, "snap": "a"}, {"op": "clock", "ms": 208, "snap": "b"}, {"op": "clock", "ms": 0, "snap": "c"}]"""), out)
        fun bytes(s: String) = File(out, "$s.png").readBytes()
        assertFalse(bytes("a").contentEquals(bytes("b")), "the bars moved between 0 and 208 ms")
        assertContentEquals(bytes("b"), bytes("c"), "a clock step of 0 ms leaves them where they are")
    }
}
