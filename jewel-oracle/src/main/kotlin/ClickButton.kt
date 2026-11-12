// The button of a click step in parity scenarios (#201): {"op": "click", ..., "button": "middle"}. Without
// "button", a click uses the primary button. Only a click takes a button: a held middle button
// would need its own press rules in the state check. Rune's runner (rune-intui/src/tests.rs) and
// scenarios/to_rune_script.py read the same field.
package oracle

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonPrimitive

/** The mouse buttons a scenario can click with. */
enum class ClickButton { Primary, Middle }

fun clickButton(step: JsonObject): ClickButton {
    val op = step["op"]?.jsonPrimitive?.content
    val name = step["button"]?.jsonPrimitive?.content ?: return ClickButton.Primary
    require(op == "click") { "only a click step takes a \"button\", not a $op step" }
    return when (name) {
        "primary" -> ClickButton.Primary
        "middle" -> ClickButton.Middle
        else -> error("unknown button \"$name\": a click takes \"primary\" or \"middle\"")
    }
}
