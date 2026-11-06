// Oracle: renders the same fixture as rune-intui with the real Jewel (Int UI standalone, light),
// on Compose's virtual clock, and dumps a PNG plus a normalized semantics tree per scene.
@file:OptIn(ExperimentalTestApi::class)

package oracle

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.*
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import java.io.File
import kotlinx.serialization.json.*
import javax.imageio.ImageIO
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.DefaultButton
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Text

const val W = 240
const val H = 112
const val SCALE = 2f

var clicksOk = 0
var clicksCancel = 0

@Composable
fun Fixture() {
    IntUiTheme(isDark = false) {
        Column(Modifier.fillMaxSize().background(androidx.compose.ui.graphics.Color.White).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                DefaultButton({ clicksOk++ }, Modifier.testTag("ok")) { Text("OK") }
                OutlinedButton({ clicksCancel++ }, Modifier.testTag("cancel")) { Text("Cancel") }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                DefaultButton({}, Modifier.testTag("ok_disabled"), enabled = false) { Text("OK") }
                OutlinedButton({}, Modifier.testTag("cancel_disabled"), enabled = false) { Text("Cancel") }
            }
        }
    }
}

/** Normalized node: same shape the comparator builds from Rune's accessibility JSON. */
fun SemanticsNode.toJson(sb: StringBuilder) {
    val c = config
    val tag = c.getOrNull(SemanticsProperties.TestTag)
    val text = c.getOrNull(SemanticsProperties.Text)?.joinToString("") { it.text }
    val role = c.getOrNull(SemanticsProperties.Role)?.toString()?.lowercase()
    val disabled = c.contains(SemanticsProperties.Disabled)
    val b = boundsInRoot
    sb.append("{\"key\":").append(tag?.let { "\"$it\"" } ?: "null")
        .append(",\"role\":").append(role?.let { "\"$it\"" } ?: "null")
        .append(",\"text\":").append(text?.let { "\"$it\"" } ?: "null")
        .append(",\"disabled\":").append(disabled)
        .append(",\"bounds\":[${b.left / SCALE},${b.top / SCALE},${b.width / SCALE},${b.height / SCALE}]")
        .append(",\"children\":[")
    children.forEachIndexed { i, ch -> if (i > 0) sb.append(','); ch.toJson(sb) }
    sb.append("]}")
}

fun main(args: Array<String>) {
    val out = File(args.getOrElse(0) { "out/jewel" }).apply { mkdirs() }
    // scene name -> (testTag, action)
    val scenes: List<Pair<String, (ComposeUiTest) -> Unit>> = listOf(
        "normal" to { _ -> },
        "ok_hovered" to { t -> t.onNodeWithTag("ok").performMouseInput { moveTo(center) } },
        "ok_pressed" to { t -> t.onNodeWithTag("ok").performMouseInput { moveTo(center); press() } },
        "cancel_hovered" to { t -> t.onNodeWithTag("cancel").performMouseInput { moveTo(center) } },
        "cancel_pressed" to { t -> t.onNodeWithTag("cancel").performMouseInput { moveTo(center); press() } },
    )
    for ((name, act) in scenes) {
        runSkikoComposeUiTest(size = androidx.compose.ui.geometry.Size(W * SCALE, H * SCALE), density = Density(SCALE)) {
            setContent { Fixture() }
            waitForIdle()
            act(this)
            mainClock.advanceTimeBy(1000)
            waitForIdle()
            val img = onRoot().captureToImage().toAwtImage()
            ImageIO.write(img, "png", File(out, "$name.png"))
            if (name == "normal") {
                val sb = StringBuilder()
                onRoot(useUnmergedTree = false).fetchSemanticsNode().toJson(sb)
                File(out, "normal.tree.json").writeText(sb.toString())
            }
        }
    }
    // Behaviour oracle: interpret every shared scenario through Compose test input (pointer at
    // coordinates, real key events), observe after every step, and capture `snap` steps.
    val scenarioDir = File(args.getOrElse(1) { "../scenarios" })
    for (file in scenarioDir.listFiles { f -> f.extension == "json" }!!.sortedBy { it.name }) {
        val sc = Json.parseToJsonElement(file.readText()).jsonObject
        val name = sc["name"]!!.jsonPrimitive.content
        val observations = JsonArray(runScenario(sc["steps"]!!.jsonArray, out))
        File(out, "steps_$name.json").writeText(Json { prettyPrint = true }.encodeToString(JsonElement.serializer(), observations))
    }
    println("wrote ${out.absolutePath}")
}

fun runScenario(steps: JsonArray, out: File): List<JsonElement> {
    val obs = mutableListOf<JsonElement>()
    runSkikoComposeUiTest(size = androidx.compose.ui.geometry.Size(W * SCALE, H * SCALE), density = Density(SCALE)) {
        clicksOk = 0; clicksCancel = 0
        setContent { Fixture() }
        waitForIdle()
        fun point(step: JsonObject): Offset {
            step["key"]?.jsonPrimitive?.content?.let { k ->
                return onNodeWithTag(k).fetchSemanticsNode().boundsInRoot.center
            }
            val a = step["at"]!!.jsonArray
            return Offset(a[0].jsonPrimitive.float * SCALE, a[1].jsonPrimitive.float * SCALE)
        }
        for (el in steps) {
            val step = el.jsonObject
            when (val op = step["op"]!!.jsonPrimitive.content) {
                "move" -> { val p = point(step); onRoot().performMouseInput { moveTo(p) } }
                "down" -> { val p = point(step); onRoot().performMouseInput { moveTo(p); press() } }
                "up" -> { val p = point(step); onRoot().performMouseInput { moveTo(p); release() } }
                "click" -> { val p = point(step); onRoot().performMouseInput { moveTo(p); press(); release() } }
                "key" -> {
                    val key = when (val n = step["name"]!!.jsonPrimitive.content) {
                        "Tab" -> androidx.compose.ui.input.key.Key.Tab
                        "Space" -> androidx.compose.ui.input.key.Key.Spacebar
                        "Enter" -> androidx.compose.ui.input.key.Key.Enter
                        else -> error("key $n")
                    }
                    onRoot().performKeyInput { pressKey(key) }
                }
                else -> error("unknown op $op")
            }
            mainClock.advanceTimeBy(500)
            waitForIdle()
            val focused = onAllNodes(isFocused()).fetchSemanticsNodes()
                .firstNotNullOfOrNull { it.config.getOrNull(SemanticsProperties.TestTag) }
            obs += buildJsonObject {
                put("clicks_ok", clicksOk); put("clicks_cancel", clicksCancel); put("focused", focused)
            }
            step["snap"]?.jsonPrimitive?.content?.let { snap ->
                ImageIO.write(onRoot().captureToImage().toAwtImage(), "png", File(out, "$snap.png"))
            }
        }
    }
    return obs
}
