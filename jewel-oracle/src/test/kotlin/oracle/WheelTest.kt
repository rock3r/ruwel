package oracle

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import fixtures.Fixture
import fixtures.Scene
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.float
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Text
import kotlin.test.Test
import org.junit.jupiter.api.condition.EnabledOnOs
import org.junit.jupiter.api.condition.OS
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A vertical list 100 pt tall over 480 pt of rows, and a horizontal one 100 pt wide over 480 pt. */
private object WheelFixture : Fixture, ScrollProbe {
    override val name = "wheel_test"
    override val width = 240
    override val height = 240
    override val scenes = listOf(Scene("normal"))
    private var down = ScrollState(0)
    private var across = ScrollState(0)

    @Composable
    override fun Content() {
        IntUiTheme(isDark = false) {
            Column {
                Column(Modifier.testTag("down").size(100.dp, 100.dp).verticalScroll(down)) {
                    for (n in 1..20) Text("Row $n", Modifier.testTag("row$n").height(24.dp))
                }
                Row(Modifier.testTag("across").size(100.dp, 40.dp).horizontalScroll(across)) {
                    for (n in 1..6) Text("Column $n", Modifier.width(80.dp))
                }
            }
        }
    }

    override fun reset() { down = ScrollState(0); across = ScrollState(0) }

    override fun observe(into: JsonObjectBuilder) {
        for ((k, at) in scrollPositions()) into.put("${k}_offset", at.offset)
    }

    override fun scrollPositions() = mapOf(
        "down" to ScrollAt(down.value / SCALE, down.maxValue / SCALE),
        "across" to ScrollAt(across.value / SCALE, across.maxValue / SCALE),
    )
}

class WheelTest {
    private fun steps(json: String): JsonArray = Json.parseToJsonElement(json).jsonArray

    private fun offsets(json: String): List<Pair<Float, Float>> {
        val out = kotlin.io.path.createTempDirectory("wheel").toFile()
        return runScenario(WheelFixture, steps(json), out).map {
            val o = it.jsonObject
            o["down_offset"]!!.jsonPrimitive.content.toFloat() to o["across_offset"]!!.jsonPrimitive.content.toFloat()
        }
    }

    // Compose scrolls a notch by a distance that depends on the host OS (MacOSCocoaConfig on macOS,
    // LinuxGnomeConfig on Linux), and the oracle stands for Jewel on macOS (Wheel.kt), so these
    // steps play only there. On Linux the calibration rightly refuses the step.
    @Test
    @EnabledOnOs(OS.MAC)
    fun `a notch scrolls 10 pt toward the end, and back`() {
        assertEquals(
            listOf(30f to 0f, 10f to 0f, 10f to 20f),
            offsets("""[
                {"op": "wheel", "key": "down", "dy": 3},
                {"op": "wheel", "key": "down", "dy": -2},
                {"op": "wheel", "key": "across", "dx": 2}
            ]"""),
        )
    }

    // Compose scrolls a notch by a distance that depends on the host OS (MacOSCocoaConfig on macOS,
    // LinuxGnomeConfig on Linux), and the oracle stands for Jewel on macOS (Wheel.kt), so these
    // steps play only there. On Linux the calibration rightly refuses the step.
    @Test
    @EnabledOnOs(OS.MAC)
    fun `a wheel stops at the end`() {
        // 480 pt of rows in 100 pt: 380 pt to scroll.
        assertEquals(380f, offsets("""[{"op": "wheel", "key": "down", "dy": 50}]""").last().first)
    }

    /** The bounds of the node keyed [key] in a tree that the oracle wrote, or null when it has none. */
    private fun boundsOf(tree: kotlinx.serialization.json.JsonObject, key: String): List<Float>? =
        if (tree["key"]?.jsonPrimitive?.content == key) tree["bounds"]!!.jsonArray.map { it.jsonPrimitive.float }
        else tree["children"]!!.jsonArray.firstNotNullOfOrNull { boundsOf(it.jsonObject, key) }

    // Compose scrolls a notch by a distance that depends on the host OS (MacOSCocoaConfig on macOS,
    // LinuxGnomeConfig on Linux), and the oracle stands for Jewel on macOS (Wheel.kt), so these
    // steps play only there. On Linux the calibration rightly refuses the step.
    @Test
    @EnabledOnOs(OS.MAC)
    fun `each snap writes the tree of its own frame`() {
        val out = kotlin.io.path.createTempDirectory("wheel").toFile()
        runScenario(WheelFixture, steps("""[
            {"op": "move", "at": [200, 200], "snap": "top"},
            {"op": "wheel", "key": "down", "dy": 1, "snap": "scrolled"}
        ]"""), out)
        fun tree(snap: String) = Json.parseToJsonElement(java.io.File(out, "$snap.tree.json").readText()).jsonObject
        // Row 2 starts 24 pt down; one notch scrolls it 10 pt up.
        assertEquals(24f, boundsOf(tree("top"), "row2")!![1])
        assertEquals(14f, boundsOf(tree("scrolled"), "row2")!![1])
    }

    @Test
    fun `a wheel step needs one axis`() {
        assertFailsWith<IllegalArgumentException> { offsets("""[{"op": "wheel", "key": "down"}]""") }
        assertFailsWith<IllegalArgumentException> { offsets("""[{"op": "wheel", "key": "down", "dx": 1, "dy": 1}]""") }
    }

    @Test
    fun `the calibration accepts 10 pt a notch and the end, and refuses anything else`() {
        val n = WheelNotches(0, 3)
        assertNull(wheelCalibration(mapOf("a" to ScrollAt(0f, 100f)), mapOf("a" to ScrollAt(30f, 100f)), n))
        assertNull(wheelCalibration(mapOf("a" to ScrollAt(90f, 100f)), mapOf("a" to ScrollAt(100f, 100f)), n))
        // Unmoved containers are not checked: the pointer was not over them.
        assertNull(wheelCalibration(mapOf("a" to ScrollAt(0f, 100f)), mapOf("a" to ScrollAt(0f, 100f)), n))
        val wrong = wheelCalibration(mapOf("a" to ScrollAt(0f, 100f)), mapOf("a" to ScrollAt(27f, 100f)), n)
        assertNotNull(wrong)
        assertTrue("scrolled a by 27.0 pt, not 30.0 pt" in wrong, wrong)
    }
}
