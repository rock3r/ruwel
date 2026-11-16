// The button of a pointer step in parity scenarios (#201, #299): {"op": "click", ..., "button": "secondary"},
// and the same on a "down" or an "up". Without "button", a step uses the primary button. An "up" lets
// go of the button its "down" held (checkHeldButtons). Rune's runner (rune-intui/src/tests.rs) and
// scenarios/to_rune_script.py read the same field.
package oracle

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** The mouse buttons a scenario can press. */
enum class ClickButton { Primary, Secondary, Middle }

/** The ops that take a "button": a click, and a press that goes down or comes up. */
val BUTTON_OPS = setOf("click", "down", "up")

fun clickButton(step: JsonObject): ClickButton {
    val op = step["op"]?.jsonPrimitive?.content
    val name = step["button"]?.jsonPrimitive?.content ?: return ClickButton.Primary
    require(op in BUTTON_OPS) { "only a click, down or up step takes a \"button\", not a $op step" }
    return when (name) {
        "primary" -> ClickButton.Primary
        "secondary" -> ClickButton.Secondary
        "middle" -> ClickButton.Middle
        else -> error("unknown button \"$name\": a step takes \"primary\", \"secondary\" or \"middle\"")
    }
}

/** Fails when an "up" lets go of another button than the "down" before it holds, naming the step. */
fun checkHeldButtons(steps: JsonArray) {
    var held: ClickButton? = null
    steps.forEachIndexed { i, s ->
        val step = s.jsonObject
        val op = step["op"]?.jsonPrimitive?.content
        when (op) {
            "down" -> held = clickButton(step)
            "up" -> {
                val b = clickButton(step)
                held?.let { require(it == b) { "step ${i + 1} (up): it lets go of the $b button, but $it is down" } }
                held = null
            }
        }
    }
}
