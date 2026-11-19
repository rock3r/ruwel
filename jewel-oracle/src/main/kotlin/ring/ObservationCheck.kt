// The observation check (#210): at each on-screen snap, the fixture's own observations (selection,
// values, counters: Fixture.observe) must equal what the headless oracle recorded after the same
// step. Both runs are Jewel, so a difference means the two runs drove Jewel differently, as when an
// on-screen Tab also delivered a KEY_TYPED '\t' that the headless input never sends (#209), and
// the golden would show a state the headless run never reached.
package ring

import java.io.File
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * The fields each runner adds to an observation itself (Main.kt's runScenario): focus, window
 * activation and hover. The state check (StateCheck.kt) covers focus and hover on screen.
 */
internal val RUNNER_FIELDS = setOf("focused", "window_active", "hovered")

/**
 * The fixture fields that differ between the headless observation [headless] and the on-screen one
 * [onScreen], one message each: a field with another value, or a field only one side has. Runner
 * fields ([RUNNER_FIELDS]) are left out.
 */
internal fun observationMismatches(headless: JsonObject, onScreen: JsonObject): List<String> {
    val fields = (headless.keys + onScreen.keys).filter { it !in RUNNER_FIELDS }.sorted()
    return fields.mapNotNull { k ->
        val h: JsonElement? = headless[k]
        val o: JsonElement? = onScreen[k]
        when {
            h == null -> "$k: not observed headless, $o on screen"
            o == null -> "$k: headless $h, not observed on screen"
            h != o -> "$k: headless $h, on screen $o"
            else -> null
        }
    }
}

/**
 * The allowed differences under [repoRoot] as one object, `{"entries": [...]}`: the entries of every
 * file in parity/allowed/ (shared.json and one file per fixture), in file name order. The comparator
 * (rune-intui/src/bin/parity/allowed.rs, `load_dir`) checks each file; the oracle only reads them.
 */
internal fun loadAllowed(repoRoot: File): JsonObject {
    val files = File(repoRoot, "parity/allowed").listFiles { f -> f.isFile && f.name.endsWith(".json") }.orEmpty().sortedBy { it.name }
    require(files.any { it.name == "shared.json" }) { "${File(repoRoot, "parity/allowed/shared.json")} is missing" }
    val entries = files.flatMap { Json.parseToJsonElement(it.readText()).jsonObject["entries"]?.jsonArray.orEmpty() }
    return buildJsonObject { put("entries", JsonArray(entries)) }
}

/** A field of one step of one scenario: what a behaviour entry of the allowed differences (parity/allowed/) names. */
internal data class StepField(val fixture: String, val scenario: String, val step: Int, val field: String)

/** A behaviour entry that gives the value Ruwel observes (`"allow": {"rune": ...}`), by its id. */
internal data class RuneValue(val id: String, val rune: JsonElement)

/**
 * The behaviour entries of [allowed] ([loadAllowed]) that give Ruwel's value. Some
 * of them say why the headless oracle differs from Jewel on screen: Jewel on screen observes what
 * Ruwel does, and the headless test input drives it differently (#209). The on-screen check holds
 * such an entry to its word ([checkObservations]).
 */
internal fun runeValues(allowed: JsonObject): Map<StepField, RuneValue> =
    allowed["entries"]!!.jsonArray.map { it.jsonObject }
        .filter { it["check"]?.jsonPrimitive?.content == "behaviour" && it["allow"]?.jsonObject?.containsKey("rune") == true }
        .associate { e ->
            val t = e["target"]!!.jsonObject
            StepField(t["fixture"]!!.jsonPrimitive.content, t["scenario"]!!.jsonPrimitive.content, t["step"]!!.jsonPrimitive.int,
                t["field"]!!.jsonPrimitive.content) to RuneValue(e["id"]!!.jsonPrimitive.content, e["allow"]!!.jsonObject["rune"]!!)
        }

/**
 * The behaviour entries of [allowed] that give Ruwel's value for [fixture], sorted by id: the ones
 * the observation check of its goldens reads. The on-screen record holds them, so `--skip-jewel`
 * refuses goldens whose entries changed since (tools/provenance.py, `observation_entries`).
 */
internal fun observationEntries(allowed: JsonObject, fixture: String): JsonArray =
    JsonArray(allowed["entries"]!!.jsonArray.map { it.jsonObject }
        .filter { e ->
            e["check"]?.jsonPrimitive?.content == "behaviour" && e["allow"]?.jsonObject?.containsKey("rune") == true &&
                e["target"]?.jsonObject?.get("fixture")?.jsonPrimitive?.content == fixture
        }
        .sortedBy { it["id"]?.jsonPrimitive?.content.orEmpty() })

/** What [checkObservations] found: the differences that fail the golden, and the ones an entry explains. */
internal data class ObservationVerdict(val wrong: List<String>, val explained: List<String>)

/**
 * The on-screen observation check of step [step] (from 1) of [scenario] of [fixture]. A field that
 * differs from the headless run fails, unless a behaviour entry in [runeValues] names this field of
 * this step and Jewel on screen observes exactly the entry's Ruwel value: then the entry is true on
 * screen, and the difference is explained. An entry whose value Jewel on screen doesn't observe
 * fails too. Entries of steps where the two runs agree are not consulted: they are Ruwel's own
 * differences from Jewel, which the comparator judges.
 */
internal fun checkObservations(fixture: String, scenario: String, step: Int, headless: JsonObject, onScreen: JsonObject,
    runeValues: Map<StepField, RuneValue>): ObservationVerdict {
    val wrong = mutableListOf<String>()
    val explained = mutableListOf<String>()
    for (m in observationMismatches(headless, onScreen)) {
        val field = m.substringBefore(":")
        val entry = runeValues[StepField(fixture, scenario, step, field)]
        when {
            entry == null -> wrong += m
            onScreen[field] == entry.rune -> explained += "$field: ${entry.id}"
            else -> wrong += "$m, and entry ${entry.id} says Jewel observes ${entry.rune}"
        }
    }
    return ObservationVerdict(wrong, explained)
}
