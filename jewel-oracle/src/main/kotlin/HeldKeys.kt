// Held keys in scenarios (issue #116): `key_down`, `key_repeat` and `key_up` steps, and the rules
// that make a scenario that holds keys valid. Main.kt (headless) and ring/OnScreenOracle.kt run the
// steps; scenarios/to_rune_script.py turns them into Rune's script events.
package oracle

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/**
 * Checks the held-key steps of a scenario before it runs: a `key_down` of a key that is not down,
 * a `key_repeat` (with a positive `count`) only of the one key that is down, a `key_up` only of a
 * key that is down, a `key` tap only of a key that is not held, and no key still down at the end.
 * Throws with the step's number and what is wrong. A key repeats only while it is the only key
 * held: a keyboard repeats only the last key that went down, and the oracle times every repeat on
 * one clock that every held key shares.
 */
fun checkHeldKeys(steps: JsonArray) {
    val down = mutableSetOf<String>()
    for ((i, el) in steps.withIndex()) {
        val step = el.jsonObject
        val op = step["op"]?.jsonPrimitive?.content ?: continue
        val name = step["name"]?.jsonPrimitive?.content
        val at = "step ${i + 1} ($op ${name ?: ""})"
        when (op) {
            "key" -> require(name !in down) { "$at: $name is held down; release it with key_up first" }
            "key_down" -> require(down.add(name!!)) { "$at: $name is already down" }
            "key_repeat" -> {
                require(name in down) { "$at: $name is not down; a key_repeat needs a key_down before it" }
                require(down.size == 1) { "$at: ${down.joinToString()} are down; a key repeats only while it is the only key held" }
                val count = step["count"]?.jsonPrimitive?.int ?: error("$at: a key_repeat needs a \"count\"")
                require(count >= 1) { "$at: the count must be at least 1, not $count" }
            }
            "key_up" -> require(down.remove(name)) { "$at: $name is not down; a key_up needs a key_down before it" }
        }
    }
    require(down.isEmpty()) { "the scenario ends with ${down.joinToString()} still down; end each held key with key_up" }
}

/** A held key repeats first after 500 ms, then every 50 ms, as in Compose's test input. */
const val INITIAL_REPEAT_MS = 500L
const val SUBSEQUENT_REPEAT_MS = 50L

/** The pause after a step while a key is held (see [HeldKeys.pause]). */
const val HELD_PAUSE_MS = 10L

/**
 * The keys a headless scenario holds, on the test clock. A held key repeats only when the scenario
 * says so, on both sides: Rune's script repeats a key only when told to, and the headless oracle
 * sends a repeat only at a `key_repeat` step, at the times [repeats] gives (SceneKeys.kt, #233).
 * Before #233 the oracle used Compose's test input, which repeats a held key by itself as its clock
 * moves on, so the oracle kept each pause between steps short of the next repeat. It still does, so
 * the timing of the existing scenarios stays the same.
 */
class HeldKeys {
    private class Held(val since: Long, var repeats: Int)
    private val held = mutableMapOf<String, Held>()

    fun down(name: String, now: Long) { held[name] = Held(now, 0) }

    fun up(name: String) { held.remove(name) }

    /** When the held key's next repeat is due, on the test clock. */
    private fun next(h: Held) = h.since + INITIAL_REPEAT_MS + h.repeats * SUBSEQUENT_REPEAT_MS

    /** When `count` more repeats of `name` are due, on the test clock. */
    fun repeats(name: String, count: Int): List<Long> {
        val h = held.getValue(name)
        val first = next(h)
        h.repeats += count
        return List(count) { first + it * SUBSEQUENT_REPEAT_MS }
    }

    /** How far to move the clock for `count` more repeats of `name`: to its last one. */
    fun repeat(name: String, count: Int, now: Long): Long = (repeats(name, count).last() - now).coerceAtLeast(0)

    /**
     * The pause after a step: `wanted`, or only [HELD_PAUSE_MS] while a key is held. Each event a
     * step injects also moves the test input's clock on, so a held key keeps the rest of its time
     * before the next repeat for the steps' own events. Before its first repeat a key can be held
     * for about fifteen steps of a few events each; after a `key_repeat` the next repeat is 50 ms
     * away, which leaves room for one step before the `key_up`. HeldKeysTest checks both.
     */
    fun pause(wanted: Long): Long = if (held.isEmpty()) wanted else minOf(wanted, HELD_PAUSE_MS)
}
