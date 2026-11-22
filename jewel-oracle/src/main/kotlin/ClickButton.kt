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

/** Whether the oracle runs on macOS, where a click with Control held is a secondary click. */
val IS_MAC_OS = System.getProperty("os.name").orEmpty().startsWith("Mac")

/**
 * The step's button. On macOS ([mac]), a primary click with "ctrl" in its "mods" is a secondary one,
 * as Compose's window makes it on screen (`isMacOsCtrlClick`, ComposeSceneMediator.desktop.kt) and
 * as Rune's does (#483): the headless oracle presses it so too.
 */
fun clickButton(step: JsonObject, mac: Boolean = IS_MAC_OS): ClickButton {
    val op = step["op"]?.jsonPrimitive?.content
    val name = step["button"]?.jsonPrimitive?.content
        ?: return if (mac && op == "click" && stepMods(step).ctrl) ClickButton.Secondary else ClickButton.Primary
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
