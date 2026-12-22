@file:OptIn(androidx.compose.ui.test.ExperimentalTestApi::class, androidx.compose.foundation.ExperimentalFoundationApi::class)

package ring

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asComposeCanvas
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import fixtures.Fixture
import fixtures.Scene
import java.io.File
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import oracle.SCALE
import oracle.runScenario
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.component.Tooltip

/** A timed fixture: a button whose Jewel tooltip shows 500 ms after the pointer comes to rest on it. */
private object TimedTooltipFixture : Fixture {
    override val name = "timed_tooltip_test"
    override val width = 240
    override val height = 120
    override val scenes = listOf(Scene("normal"))
    override val timed = true
    override val popups = listOf(oracle.PopupSpec("tip", anchor = "button", shadow = 12f, marker = "text", focusable = false))

    @Composable
    override fun Content() {
        IntUiTheme(isDark = false) {
            Box(Modifier.fillMaxSize().background(JewelTheme.globalColors.panelBackground).padding(16.dp)) {
                Tooltip(tooltip = { Text("A tooltip", Modifier.testTag("text")) }) {
                    OutlinedButton({}, Modifier.testTag("button")) { Text("Button") }
                }
            }
        }
    }

    override fun reset() {}
    override fun observe(into: JsonObjectBuilder) {}
}

/**
 * #282: a timed fixture's paused scene, which the on-screen oracle draws, plays pointer steps as the
 * headless oracle does, and its popups show in the drawing, without a shadow since Jewel draws
 * them as native popups (#388).
 */
class TimedSceneTest {
    private val steps = """[{"op": "move", "key": "button", "snap": "rest"}, {"op": "clock", "ms": 400, "snap": "early"}, {"op": "clock", "ms": 64, "snap": "before"}, {"op": "clock", "ms": 48, "snap": "shown"}]"""

    private fun pixels(img: org.jetbrains.skia.Image): IntArray {
        val bmp = org.jetbrains.skia.Bitmap().apply { allocN32Pixels(img.width, img.height) }
        img.readPixels(bmp, 0, 0)
        val bytes = bmp.readPixels()!!
        return IntArray(img.width * img.height) { i -> java.nio.ByteBuffer.wrap(bytes, i * 4, 4).int }
    }

    /** The scene's frame after each step, drawn one to one on a CPU surface. */
    private fun drawn(): List<IntArray> = ClockedScene(TimedTooltipFixture).use { c ->
        c.start()
        Json.parseToJsonElement(steps).jsonArray.map { step ->
            c.perform(step.jsonObject)
            val surface = org.jetbrains.skia.Surface.makeRasterN32Premul((240 * SCALE).toInt(), (120 * SCALE).toInt())
            c.draw(surface.canvas.asComposeCanvas())
            pixels(surface.makeImageSnapshot())
        }
    }

    private fun headless(): Map<String, IntArray> {
        val out = kotlin.io.path.createTempDirectory("timed").toFile()
        runScenario(TimedTooltipFixture, Json.parseToJsonElement(steps).jsonArray, out)
        return listOf("rest", "early", "before", "shown").associateWith { pixels(org.jetbrains.skia.Image.makeFromEncoded(File(out, "$it.png").readBytes())) }
    }

    /** The box, in pixels, where [a] and [b] differ: left, top, right, bottom; null when they don't. */
    private fun diffBox(a: IntArray, b: IntArray, w: Int): IntArray? {
        var box: IntArray? = null
        for (i in a.indices) if (a[i] != b[i]) {
            val x = i % w; val y = i / w
            box = box?.apply { this[0] = minOf(this[0], x); this[1] = minOf(this[1], y); this[2] = maxOf(this[2], x); this[3] = maxOf(this[3], y) }
                ?: intArrayOf(x, y, x, y)
        }
        return box
    }

    /**
     * With native popups (#388), Jewel draws no shadow or border inside the popup
     * (`popupShadowAndBorder` draws nothing when the flag is on), so the scene shows only the
     * tooltip's own box: its text plus 12/9 pt of padding, 15.5 + 18 pt high at most.
     */
    @Test
    fun theTooltipShowsInTheSceneWithoutAShadow() {
        val w = (240 * SCALE).toInt()
        val (_, early, before, shown) = drawn()
        // The button's hover has settled by 416 ms, and the tooltip waits until 500 ms.
        assertTrue(diffBox(early, before, w) == null, "no tooltip 480 ms after the pointer came to rest")
        val box = assertNotNullBox(diffBox(before, shown, w))
        val height = (box[3] - box[1] + 1) / SCALE
        println("tooltip change box ${box.toList()} px, $height pt high")
        assertTrue(height <= 15.5f + 18f + 1f, "no shadow spreads past the tooltip: the change is ${box.toList()}, $height pt high")
        // Under the tooltip's box the panel is as it was.
        val below = (box[3] + 4) * w + (box[0] + box[2]) / 2
        assertTrue(shown[below] == before[below], "nothing darkens the panel below the tooltip")
    }

    /**
     * The scene's frames are the headless ones. Only the tooltip differs: the scene cuts it to whole
     * points as its window is on screen (ClockedSceneTest, #550), so its box is left out.
     */
    @Test
    fun theSceneShowsTheHeadlessFrames() {
        val scene = drawn()
        val headless = headless()
        listOf("rest", "early", "before").forEachIndexed { i, snap -> assertContentEquals(headless.getValue(snap), scene[i], "the $snap frame") }
        val w = (240 * SCALE).toInt()
        val shown = headless.getValue("shown")
        val tip = assertNotNullBox(diffBox(headless.getValue("before"), shown, w))
        val point = SCALE.toInt()
        val outside = { i: Int -> i % w !in tip[0] - point..tip[2] || i / w !in tip[1] - point..tip[3] }
        assertContentEquals(shown.filterIndexed { i, _ -> outside(i) }, scene[3].filterIndexed { i, _ -> outside(i) }, "the shown frame around the tooltip")
    }

    private fun assertNotNullBox(box: IntArray?): IntArray { assertTrue(box != null, "the tooltip shows 528 ms after the pointer came to rest"); return box!! }
}
