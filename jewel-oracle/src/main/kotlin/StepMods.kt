// The modifier keys of a click or key step in parity scenarios (#207):
// {"op": "click", ..., "mods": ["shift", "meta"]}. The names are macOS's, where the oracle runs:
// "meta" is ⌘, "ctrl" is Control, "alt" is Option. Only a click and a key take modifiers, and an
// unknown name stops the run. Rune's runner (rune-intui/src/tests.rs) and scenarios/to_rune_script.py
// read the same field.
package oracle

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonPrimitive

/** The modifier keys a step holds while it runs. */
data class StepMods(val shift: Boolean = false, val ctrl: Boolean = false, val meta: Boolean = false, val alt: Boolean = false) {
    val any get() = shift || ctrl || meta || alt
}

fun stepMods(step: JsonObject): StepMods {
    val names = step["mods"]?.jsonArray?.map { it.jsonPrimitive.content } ?: return StepMods()
    val op = step["op"]?.jsonPrimitive?.content
    require(op == "click" || op == "key") { "only a click or a key step takes \"mods\", not a $op step" }
    for (n in names) require(n in setOf("shift", "ctrl", "meta", "alt")) { "unknown modifier \"$n\": use shift, ctrl, meta or alt" }
    return StepMods("shift" in names, "ctrl" in names, "meta" in names, "alt" in names)
}
