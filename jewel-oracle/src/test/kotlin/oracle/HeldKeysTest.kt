package oracle

import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.testTag
import fixtures.Fixture
import fixtures.Scene
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.DefaultButton
import org.jetbrains.jewel.ui.component.Text
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

/** A Jewel button that counts its clicks and every key down it sees, repeats included. */
private object HeldKeyFixture : Fixture {
    override val name = "held_keys_test"
    override val scenes = listOf(Scene("normal"))
    var clicks = 0
    var downs = 0

    @Composable
    override fun Content() {
        IntUiTheme(isDark = false) {
            Column {
                DefaultButton(
                    { clicks++ },
                    Modifier.testTag("b").onPreviewKeyEvent { if (it.type == KeyEventType.KeyDown) downs++; false },
                ) { Text("B") }
            }
        }
    }

    override fun reset() { clicks = 0; downs = 0 }

    override fun observe(into: JsonObjectBuilder) { into.put("clicks", clicks); into.put("downs", downs) }
}

class HeldKeysTest {
    private fun steps(json: String): JsonArray = Json.parseToJsonElement(json).jsonArray

    private fun last(steps: JsonArray): Pair<Int, Int> {
        val out = kotlin.io.path.createTempDirectory("held").toFile()
        val obs = runScenario(HeldKeyFixture, steps, out).last().jsonObject
        return obs["clicks"]!!.jsonPrimitive.content.toInt() to obs["downs"]!!.jsonPrimitive.content.toInt()
    }

    @Test
    fun aHeldSpaceWithFiveRepeatsClicksOnceAndRepeatsExactlyFiveTimes() {
        val (clicks, downs) = last(steps("""[
            {"op":"key","name":"Tab"},
            {"op":"key_down","name":"Space"},
            {"op":"key_repeat","name":"Space","count":5},
            {"op":"key_up","name":"Space"}
        ]"""))
        assertEquals(1, clicks, "one activation for the whole hold")
        assertEquals(1 + 5, downs, "the press, then exactly the five repeats asked for")
    }

    @Test
    fun aKeyHeldAcrossOtherStepsRepeatsOnlyWhenTheScenarioSays() {
        // Each step pauses; with 500 ms pauses Compose's test input would repeat the held key.
        val (clicks, downs) = last(steps("""[
            {"op":"key","name":"Tab"},
            {"op":"key_down","name":"Space"},
            {"op":"move","at":[200,100]},
            {"op":"move","at":[210,100]},
            {"op":"move","at":[220,100]},
            {"op":"key_up","name":"Space"}
        ]"""))
        assertEquals(1 to 1, clicks to downs)
    }

    @Test
    fun oneStepFitsBetweenARepeatAndTheRelease() {
        val (clicks, downs) = last(steps("""[
            {"op":"key","name":"Tab"},
            {"op":"key_down","name":"Space"},
            {"op":"key_repeat","name":"Space","count":2},
            {"op":"move","at":[200,100]},
            {"op":"key_up","name":"Space"}
        ]"""))
        assertEquals(1 to 3, clicks to downs)
    }

    @Test
    fun invalidHeldKeyStepsAreRefusedWithAClearError() {
        fun refused(json: String) = assertFailsWith<IllegalArgumentException> { checkHeldKeys(steps(json)) }.message!!
        assertTrue("Space is not down; a key_up needs a key_down before it" in refused("""[{"op":"key_up","name":"Space"}]"""))
        assertTrue("a key_repeat needs a key_down" in refused("""[{"op":"key_repeat","name":"Space","count":2}]"""))
        assertTrue("already down" in refused("""[{"op":"key_down","name":"Space"},{"op":"key_down","name":"Space"},{"op":"key_up","name":"Space"}]"""))
        assertTrue("still down" in refused("""[{"op":"key_down","name":"Enter"}]"""))
        assertTrue("held down" in refused("""[{"op":"key_down","name":"Space"},{"op":"key","name":"Space"},{"op":"key_up","name":"Space"}]"""))
        assertTrue("at least 1" in refused("""[{"op":"key_down","name":"Space"},{"op":"key_repeat","name":"Space","count":0},{"op":"key_up","name":"Space"}]"""))
        assertTrue("only key held" in refused("""[{"op":"key_down","name":"Space"},{"op":"key_down","name":"Enter"},{"op":"key_repeat","name":"Enter","count":2},{"op":"key_up","name":"Enter"},{"op":"key_up","name":"Space"}]"""))
        // Two keys held at once, each released, is fine.
        checkHeldKeys(steps("""[{"op":"key_down","name":"Space"},{"op":"key_down","name":"Enter"},{"op":"key_up","name":"Space"},{"op":"key_up","name":"Enter"}]"""))
    }
}
