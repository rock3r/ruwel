package oracle

import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import fixtures.Fixture
import fixtures.Scene
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.lazy.tree.buildTree
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.LazyTree
import org.jetbrains.jewel.ui.component.Text
import kotlin.io.path.createTempDirectory
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

/** Jewel's own tree, counting what it reads as single and double clicks. Row a is at (20, 12), b at (20, 36). */
private object DoubleClickProbe : Fixture {
    override val name = "double_click_probe"
    override val scenes = listOf(Scene("normal"))
    var clicks = 0
    var doubles = 0
    private val tree = buildTree { addLeaf("A", id = "a"); addLeaf("B", id = "b") }
    @Composable override fun Content() {
        IntUiTheme(isDark = false) {
            LazyTree(tree, Modifier.size(200.dp, 100.dp), onElementClick = { clicks++ }, onElementDoubleClick = { doubles++ }) {
                Text(it.data)
            }
        }
    }
    override fun reset() { clicks = 0; doubles = 0 }
    override fun observe(into: JsonObjectBuilder) { into.put("clicks", clicks); into.put("double_clicks", doubles) }
}

class ClickSpacingTest {
    private fun run(steps: String) =
        runScenario(DoubleClickProbe, Json.parseToJsonElement(steps).jsonArray, createTempDirectory().toFile()).last().jsonObject
            .let { it["clicks"]!!.jsonPrimitive.int to it["double_clicks"]!!.jsonPrimitive.int }

    @Test
    fun aClickWaitsUntilTheGapAfterTheLastOne() {
        val s = ClickSpacing()
        assertEquals(0, s.wait(1000), "the first click waits for nothing")
        s.clicked(1000)
        assertEquals(CLICK_GAP_MS, s.wait(1000))
        assertEquals(100, s.wait(1500))
        assertEquals(0, s.wait(1000 + CLICK_GAP_MS))
        assertEquals(true, clicks("click") && clicks("double_click") && !clicks("down") && !clicks("up"))
    }

    /** Fails if the headless runner leaves two click steps close enough for a double click. */
    @Test
    fun twoClickStepsOnOneRowAreTwoSingleClicksToJewel() {
        assertEquals(2 to 0, run("""[{"op": "click", "at": [20, 12]}, {"op": "click", "at": [20, 12]}]"""))
    }

    @Test
    fun aDoubleClickStepIsADoubleClickToJewel() {
        assertEquals(1 to 1, run("""[{"op": "double_click", "at": [20, 12]}]"""))
        assertEquals(2 to 1, run("""[{"op": "click", "at": [20, 36]}, {"op": "double_click", "at": [20, 12]}]"""), "a click before it does not change it")
    }

    /** Moving the clock on would repeat the held key, so the runner refuses instead of waiting. */
    @Test
    fun twoClicksWhileAKeyIsHeldAreRefused() {
        assertFailsWith<IllegalArgumentException> {
            run("""[{"op": "key_down", "name": "Space"}, {"op": "click", "at": [20, 12]}, {"op": "click", "at": [20, 12]}, {"op": "key_up", "name": "Space"}]""")
        }
    }
}
