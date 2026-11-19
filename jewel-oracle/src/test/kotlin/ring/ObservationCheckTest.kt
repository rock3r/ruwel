package ring

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject

/** #210: the on-screen oracle's check of the fixture's own observations against the headless run's. */
class ObservationCheckTest {
    private fun obs(json: String) = Json.parseToJsonElement(json).jsonObject

    @Test
    fun theSameObservationsPass() {
        val o = """{"multi_selected": ["multi_r1"], "multi_anchor": 1, "focused": "multi", "window_active": true}"""
        assertEquals(emptyList(), observationMismatches(obs(o), obs(o)))
    }

    /** #209: a Tab on screen set the list's anchor without selecting a row. */
    @Test
    fun aFieldThatDiffersIsNamedWithBothValues() {
        val headless = obs("""{"multi_selected": [], "multi_anchor": -1, "clicks_ok": 0}""")
        val onScreen = obs("""{"multi_selected": [], "multi_anchor": 0, "clicks_ok": 0}""")
        assertEquals(listOf("multi_anchor: headless -1, on screen 0"), observationMismatches(headless, onScreen))
    }

    @Test
    fun aFieldOnlyOneSideHasIsReported() {
        assertEquals(listOf("clicks_ok: headless 1, not observed on screen", "extra: not observed headless, true on screen"),
            observationMismatches(obs("""{"clicks_ok": 1}"""), obs("""{"extra": true}""")))
    }

    /** Focus, window activation and hover are the runner's own fields, which the state check covers. */
    @Test
    fun theRunnersOwnFieldsAreLeftOut() {
        assertEquals(emptyList(), observationMismatches(
            obs("""{"focused": "a", "window_active": true, "hovered": "a", "value": 3}"""),
            obs("""{"focused": null, "window_active": false, "value": 3}""")))
    }

    private val entries = runeValues(obs("""{"entries": [
        {"id": "tab-selects-nothing", "check": "behaviour", "target": {"fixture": "lists", "scenario": "keyboard", "step": 1, "field": "multi_selected"}, "allow": {"rune": []}},
        {"id": "pixels", "check": "pixels", "target": {"component": "a", "scene": "s", "field": "chrome_ratio"}, "allow": {"max": 0.1}}
    ]}"""))

    @Test
    fun onlyBehaviourEntriesWithARuneValueAreRead() {
        assertEquals(mapOf(StepField("lists", "keyboard", 1, "multi_selected") to RuneValue("tab-selects-nothing", Json.parseToJsonElement("[]"))), entries)
    }

    /** #209: on screen a Tab anchors the list and selects nothing, as the entry says; headless it selects row 0. */
    @Test
    fun aDifferenceIsExplainedWhenTheEntryIsTrueOnScreen() {
        val v = checkObservations("lists", "keyboard", 1, obs("""{"multi_selected": ["multi_r0"]}"""), obs("""{"multi_selected": []}"""), entries)
        assertEquals(ObservationVerdict(emptyList(), listOf("multi_selected: tab-selects-nothing")), v)
    }

    @Test
    fun anEntryThatIsNotTrueOnScreenFails() {
        val v = checkObservations("lists", "keyboard", 1, obs("""{"multi_selected": ["multi_r0"]}"""), obs("""{"multi_selected": ["multi_r1"]}"""), entries)
        assertEquals(listOf("""multi_selected: headless ["multi_r0"], on screen ["multi_r1"], and entry tab-selects-nothing says Jewel observes []"""), v.wrong)
    }

    @Test
    fun aDifferenceAtAnotherStepIsNotExplained() {
        val v = checkObservations("lists", "keyboard", 2, obs("""{"multi_selected": ["multi_r0"]}"""), obs("""{"multi_selected": []}"""), entries)
        assertEquals(listOf("""multi_selected: headless ["multi_r0"], on screen []"""), v.wrong)
    }

    /**
     * The Tab differences that the on-screen capture found (#210) are gone: the headless oracle
     * sends the typed '\t' too (SceneKeys.kt, #9), so the real file needs no entry for them.
     */
    @Test
    fun theRepositoryNeedsNoEntriesForTheTabDifferences() {
        val root = java.io.File(System.getProperty("oracle.repoRoot"))
        val real = runeValues(loadAllowed(root))
        for ((fx, sc, field) in listOf(Triple("selectable_lists", "keyboard", "multi_selected"), Triple("speed_search_lists", "keys", "ss_files_selected"),
                                       Triple("trees", "keyboard", "tree_selected"))) {
            assertEquals(null, real[StepField(fx, sc, 1, field)], "$fx $sc $field")
        }
    }

    /** The entries of shared.json and of every fixture's file in parity/allowed/ read as one list. */
    @Test
    fun theAllowedFilesMergeIntoOneList() {
        val root = kotlin.io.path.createTempDirectory("allowed").toFile()
        try {
            val dir = java.io.File(root, "parity/allowed").apply { mkdirs() }
            java.io.File(dir, "shared.json").writeText("""{"version": 1, "entries": [], "shims": []}""")
            java.io.File(dir, "lists.json").writeText("""{"version": 1, "entries": [
                {"id": "b", "check": "behaviour", "allow": {"rune": []}, "target": {"fixture": "lists", "scenario": "k", "step": 1, "field": "f"}}]}""")
            java.io.File(dir, "trees.json").writeText("""{"version": 1, "entries": [
                {"id": "e", "check": "behaviour", "allow": {"rune": 0}, "target": {"fixture": "trees", "scenario": "k", "step": 1, "field": "f"}}]}""")
            java.io.File(dir, "notes.txt").writeText("not read")
            assertEquals(setOf(StepField("lists", "k", 1, "f"), StepField("trees", "k", 1, "f")), runeValues(loadAllowed(root)).keys)
        } finally {
            root.deleteRecursively()
        }
    }

    /**
     * What the on-screen record holds for a fixture: its behaviour entries that give Ruwel's value,
     * sorted by id, as `observation_entries` in tools/provenance.py picks them. Pixel entries,
     * entries without a Ruwel value and other fixtures' entries are left out.
     */
    @Test
    fun theRecordHoldsAFixturesEntriesWithARuwelValueSortedById() {
        val allowed = obs("""{"entries": [
            {"id": "b", "check": "behaviour", "allow": {"rune": []}, "target": {"fixture": "lists", "scenario": "k", "step": 1, "field": "f"}},
            {"id": "a", "check": "behaviour", "allow": {"rune": null}, "target": {"fixture": "lists", "scenario": "k", "step": 2, "field": "f"}},
            {"id": "c", "check": "behaviour", "allow": {"max": 1}, "target": {"fixture": "lists", "scenario": "k", "step": 3, "field": "f"}},
            {"id": "d", "check": "pixels", "allow": {"rune": 1}, "target": {"fixture": "lists", "scene": "normal", "field": "f"}},
            {"id": "e", "check": "behaviour", "allow": {"rune": 0}, "target": {"fixture": "trees", "scenario": "k", "step": 1, "field": "f"}}]}""")
        assertEquals(listOf("a", "b"), observationEntries(allowed, "lists").map { it.jsonObject["id"]!!.toString().trim('"') })
        assertEquals(listOf("e"), observationEntries(allowed, "trees").map { it.jsonObject["id"]!!.toString().trim('"') })
        assertEquals(0, observationEntries(allowed, "buttons").size)
    }
}
