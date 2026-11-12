package oracle

import fixtures.PopupsFixture
import fixtures.SelectableListsFixture
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The headless runner sends input to the Compose scene as a desktop window does (#233), so an open
 * focusable popup behaves as on screen. Each test plays steps on the popups fixture through
 * [runScenario], the oracle's own path.
 */
class SceneKeysTest {
    private fun play(json: String): List<JsonObject> {
        val out = kotlin.io.path.createTempDirectory("scene_keys").toFile()
        return runScenario(PopupsFixture, Json.parseToJsonElement(json).jsonArray, out).map { it.jsonObject }
    }

    private fun JsonObject.shown() = this["popup_shown"]!!.jsonPrimitive.content.toBoolean()
    private fun JsonObject.itemClicks() = this["item_clicks"]!!.jsonPrimitive.content.toInt()
    private fun JsonObject.focused() = this["focused"]!!.jsonPrimitive.contentOrNull

    @Test
    fun escapeClosesAnOpenPopup() {
        // Compose closes the popup through the window's back navigation, which the runner now runs.
        val obs = play("""[{"op":"click","key":"popup_open"},{"op":"key","name":"Escape"}]""")
        assertEquals(true, obs[0].shown())
        assertEquals(false, obs[1].shown(), "Escape closes the popup")
    }

    @Test
    fun escapeWithNoPopupChangesNothing() {
        val obs = play("""[{"op":"key","name":"Tab"},{"op":"key","name":"Escape"}]""")
        assertEquals(false, obs[1].shown())
        assertEquals("popup_open", obs[1].focused(), "the focus stays where it was")
    }

    @Test
    fun keysGoToTheOpenPopupAndNotToTheContentBehind() {
        // The opener has the focus when the popup opens. Space would press it, which closes the
        // popup (its onClick toggles it); the popup takes the key instead. Tab moves the focus into
        // the popup, and Space then presses the item.
        val obs = play("""[
            {"op":"click","key":"popup_open"},
            {"op":"key","name":"Space"},
            {"op":"key","name":"Tab"},
            {"op":"key","name":"Space"}
        ]""")
        assertEquals(listOf(true, true, true, true), obs.map { it.shown() }, "no key reached the opener")
        assertEquals("popup_item", obs[2].focused())
        assertEquals(listOf(0, 0, 0, 1), obs.map { it.itemClicks() })
    }

    @Test
    fun aPressOutsideIsConsumedAndClosesThePopup() {
        // A click on the opener is outside the popup: the popup closes, and the opener does not see
        // the click, or it would open the popup again.
        val obs = play("""[{"op":"click","key":"popup_open"},{"op":"click","key":"popup_open"}]""")
        assertEquals(listOf(true, false), obs.map { it.shown() })
    }

    @Test
    fun aHeldKeyRepeatsOnlyAtAKeyRepeatStep() {
        // Repeats of Space go to the item inside the popup; a Jewel button clicks once per press.
        val obs = play("""[
            {"op":"click","key":"popup_open"},
            {"op":"key","name":"Tab"},
            {"op":"key_down","name":"Space"},
            {"op":"key_repeat","name":"Space","count":3},
            {"op":"key_up","name":"Space"}
        ]""")
        assertEquals(1, obs.last().itemClicks())
        assertEquals(true, obs.last().shown())
    }

    @Test
    fun aKeyStepsModifiersReachJewel() {
        // Shift+Down adds a row to the selection of a multiple-selection list, and ⌘A selects every
        // row that can be selected; without their modifiers they would move the selection instead.
        val out = kotlin.io.path.createTempDirectory("scene_keys_mods").toFile()
        val obs = runScenario(SelectableListsFixture, Json.parseToJsonElement("""[
            {"op":"key","name":"Tab"},
            {"op":"key","name":"Down"},
            {"op":"key","name":"Down","mods":["shift"]},
            {"op":"key","name":"A","mods":["meta"]}
        ]""").jsonArray, out).map { it.jsonObject }
        fun selected(o: JsonObject) = o["multi_selected"]!!.jsonArray.map { it.jsonPrimitive.content }
        assertEquals(listOf("multi_r1"), selected(obs[1]))
        assertEquals(listOf("multi_r1", "multi_r2"), selected(obs[2]), "Shift+Down extends the selection")
        assertTrue(selected(obs[3]).size > 2, "⌘A selects every selectable row: ${selected(obs[3])}")
    }

    @Test
    fun theRepeatTimesFollowTheKeyboardsDelays() {
        val h = HeldKeys()
        h.down("Space", 1000)
        assertEquals(listOf(1500L, 1550L, 1600L), h.repeats("Space", 3))
        assertEquals(listOf(1650L), h.repeats("Space", 1))
        assertEquals(1750L - 1700L, HeldKeys().apply { down("Space", 1200) }.repeat("Space", 2, 1700))
    }
}
