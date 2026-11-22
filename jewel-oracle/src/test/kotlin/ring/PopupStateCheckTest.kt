@file:OptIn(ExperimentalTestApi::class)

package ring

import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.performMouseInput
import fixtures.PopupsFixture
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.serialization.json.*
import oracle.focusedKey
import oracle.mainRoot
import oracle.nodeWithKey
import oracle.pointerCentre
import oracle.repoRoot
import oracle.windowFocusedKey
import oracle.runComposeTest
import oracle.runScenario
import oracle.writeTree

/**
 * The on-screen state check of the popups fixture (#206), against the headless run: for each step
 * of its scenario, the hover the check expects, from normal.tree.json and the popups open after the
 * step, is the hover the headless oracle observed. Before the fix for the on-screen gate of #222,
 * the check expected the Open button hovered after the click that opens the focusable popup. With
 * native popups (#388) the popup takes no pointer outside it, so the Open button stays hovered, in
 * both the check and the headless run.
 */
class PopupStateCheckTest {
    @Test
    fun theExpectedHoverIsTheHoverTheHeadlessOracleSaw() {
        val out = kotlin.io.path.createTempDirectory("popup-state").toFile()
        runComposeTest(PopupsFixture) {
            PopupsFixture.reset()
            setContent { PopupsFixture.Content() }
            waitForIdle()
            writeTree(PopupsFixture, File(out, "normal.tree.json"))
        }
        val normal = controls(Json.parseToJsonElement(File(out, "normal.tree.json").readText()).jsonObject)
        val sc = Json.parseToJsonElement(File(repoRoot(), "scenarios/popups/open_and_pick.json").readText()).jsonObject
        val steps = sc["steps"]!!.jsonArray.map { it.jsonObject }
        val popupsJson = mutableListOf<JsonElement>()
        val obs = runScenario(PopupsFixture, JsonArray(steps), out, popupsJson).map { it.jsonObject }
        val popups = popupsJson.map { openPopups(it.jsonObject, PopupsFixture.popups) }
        val tracked = setOf("popup_open", "popup_item")
        for ((i, step) in steps.withIndex()) {
            val before = normal + (popups.getOrNull(i - 1)?.controls ?: emptyMap())
            // A step at a key aims at its centre, as the on-screen oracle does; one with "at" at that point.
            val pointer = step["key"]?.jsonPrimitive?.content?.let { before.getValue(it).centre }
                ?: step["at"]!!.jsonArray.let { it[0].jsonPrimitive.int to it[1].jsonPrimitive.int }
            val expected = expectedState(step["op"]!!.jsonPrimitive.content, pointer, false, normal + popups[i].controls,
                tracked, false, null, popups[i].boxes)
            val observed = obs[i]["hovered"]?.jsonPrimitive?.contentOrNull
            assertEquals(setOfNotNull(observed), expected.hovered, "step ${i + 1}")
        }
    }

    /**
     * Real Jewel, headless: after the popup's item is clicked, the focus state Jewel holds passes the
     * check with the item focused and the opener keeping the window's focus, and fails without it.
     */
    @Test
    fun theOpenersRetainedFocusPassesTheCheck() = runComposeTest(PopupsFixture) {
        PopupsFixture.reset()
        setContent { PopupsFixture.Content() }
        waitForIdle()
        val specs = PopupsFixture.popups
        fun click(key: String) {
            val c = nodeWithKey(key, emptyList(), specs).pointerCentre()
            mainRoot(specs).performMouseInput { moveTo(c); press(); release() }
            mainClock.advanceTimeBy(700)
            waitForIdle()
        }
        click("popup_open")
        click("popup_item")
        val actual = PopupsFixture.states.snapshot()
        val focus = focusedKey(emptyList(), popups = specs)
        val window = windowFocusedKey(emptyList(), popups = specs)
        assertEquals("popup_item" to "popup_open", focus to window)
        // Only the focus lines: this test does not place the pointer.
        fun focusMismatches(e: Expected) = stateMismatches(e, actual).filter { " focused, " in it }
        assertEquals(emptyList(), focusMismatches(expectedState("click", null, false, emptyMap(), actual.keys, true, focus, windowFocus = window)))
        assertTrue(focusMismatches(expectedState("click", null, false, emptyMap(), actual.keys, true, focus)).single().startsWith("popup_open should not be focused"))
    }
}
