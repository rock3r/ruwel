@file:OptIn(androidx.compose.ui.test.ExperimentalTestApi::class)

package ring

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asComposeCanvas
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.PopupPositionProvider
import fixtures.Fixture
import fixtures.IndeterminateProgressBarsFixture
import fixtures.Scene
import java.io.File
import javax.imageio.ImageIO
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.jsonArray
import oracle.SCALE
import oracle.runScenario
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Popup

/** A clocked fixture whose content fails to compose. */
private object BrokenClockedFixture : Fixture {
    override val name = "broken_clocked"
    override val scenes = listOf(Scene("normal"))
    override val clocked = true
    @Composable override fun Content() { Box(Modifier.fillMaxSize()); error("this fixture fails on purpose") }
    override fun reset() {}
    override fun observe(into: JsonObjectBuilder) {}
}

/** A clocked fixture with a red popup of 30.5 × 12.5 dp at 10.5, 30.5 dp. */
private object HalfPointPopupFixture : Fixture {
    override val name = "half_point_popup"
    override val width = 100
    override val height = 60
    override val scenes = listOf(Scene("normal"))
    override val clocked = true
    private val at = object : PopupPositionProvider {
        override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize) =
            anchorBounds.topLeft + IntOffset((10.5f * SCALE).toInt(), (30.5f * SCALE).toInt())
    }
    @Composable override fun Content() = IntUiTheme(isDark = false) {
        Box(Modifier.fillMaxSize()) {
            Popup(at, CornerSize(0.dp), onDismissRequest = { _: InputMode -> }) { Box(Modifier.size(30.5.dp, 12.5.dp).background(Color.Red)) }
        }
    }
    override fun reset() {}
    override fun observe(into: JsonObjectBuilder) {}
}

/** #247: the clocked scene that the on-screen oracle draws on the window's canvas. */
class ClockedSceneTest {
    /** The scene's pixels after [ms] ms, drawn one to one on a CPU surface, as RGBA bytes. */
    private fun drawn(fixture: Fixture, ms: List<Long>): ByteArray = ClockedScene(fixture).use { c ->
        c.start()
        ms.forEach { c.advanceMs(it) }
        val surface = org.jetbrains.skia.Surface.makeRasterN32Premul((fixture.width * SCALE).toInt(), (fixture.height * SCALE).toInt())
        c.draw(surface.canvas.asComposeCanvas())
        val bmp = org.jetbrains.skia.Bitmap().apply { allocN32Pixels(surface.width, surface.height) }
        surface.readPixels(bmp, 0, 0)
        bmp.readPixels()!!
    }

    private fun headless(fixture: Fixture, snap: String, steps: String): ByteArray {
        val out = kotlin.io.path.createTempDirectory("clocked").toFile()
        runScenario(fixture, Json.parseToJsonElement(steps).jsonArray, out)
        val img = ImageIO.read(File(out, "$snap.png"))
        val surface = org.jetbrains.skia.Image.makeFromEncoded(File(out, "$snap.png").readBytes())
        val bmp = org.jetbrains.skia.Bitmap().apply { allocN32Pixels(img.width, img.height) }
        surface.readPixels(bmp, 0, 0)
        return bmp.readPixels()!!
    }

    /**
     * On screen, JDialogRenderer rounds a popup window's place and size down to whole points, and the
     * window cuts its content. A popup drawn in the scene must show the same pixels (#550).
     */
    @Test
    fun aPopupIsCutToWholePointsAsItsWindowIs() {
        val pixels = drawn(HalfPointPopupFixture, emptyList())
        val across = (HalfPointPopupFixture.width * SCALE).toInt()
        // Red is 0, 0, 255 in the bitmap's BGRA.
        val red = (0 until pixels.size / 4).filter { pixels[4 * it] == 0.toByte() && pixels[4 * it + 1] == 0.toByte() && pixels[4 * it + 2] == (-1).toByte() }
        assertTrue(red.isNotEmpty(), "the scene shows the popup")
        val dp = listOf(red.minOf { it % across }, red.minOf { it / across }, red.maxOf { it % across } + 1, red.maxOf { it / across } + 1).map { it / SCALE }
        assertEquals(listOf(10f, 30f, 40f, 42f), dp, "the popup's left, top, right and bottom, in dp")
    }

    @Test
    fun theSceneFieldIsThere() {
        // Fails with "the field scene was not found in SkikoComposeUiTest of Compose <version>"
        // when a Compose update renames it.
        ClockedScene(IndeterminateProgressBarsFixture).use { it.start() }
    }

    /** The scene shows what the headless oracle captures at the same clock steps. */
    @Test
    fun theSceneShowsTheHeadlessFrameAtTheSameTime() {
        val expected = headless(IndeterminateProgressBarsFixture, "b", """[{"op": "clock", "ms": 0}, {"op": "clock", "ms": 208, "snap": "b"}]""")
        assertContentEquals(expected, drawn(IndeterminateProgressBarsFixture, listOf(208)))
        val start = headless(IndeterminateProgressBarsFixture, "a", """[{"op": "clock", "ms": 0, "snap": "a"}]""")
        assertTrue(!start.contentEquals(expected), "the frames at 0 and 208 ms differ")
    }

    /** The scene drawn by the clocked scene itself moves with a clock step. */
    @Test
    fun theSceneDrawnAt208MsDiffersFromTheOneAt0Ms() {
        assertTrue(!drawn(IndeterminateProgressBarsFixture, listOf(0)).contentEquals(drawn(IndeterminateProgressBarsFixture, listOf(208))))
    }

    /** No drawing while the test thread may change the scene: before the start, and after close. */
    @Test
    fun itDrawsNothingWhileNotWaitingForACommand() {
        val surface = org.jetbrains.skia.Surface.makeRasterN32Premul(8, 8)
        val c = ClockedScene(IndeterminateProgressBarsFixture)
        assertTrue(!c.draw(surface.canvas.asComposeCanvas()), "nothing before start")
        c.start()
        assertTrue(c.draw(surface.canvas.asComposeCanvas()), "it draws between commands")
        c.close()
        assertTrue(!c.draw(surface.canvas.asComposeCanvas()), "nothing after close")
    }

    @Test
    fun aTestThatFailsFailsTheStartWithItsReason() {
        val e = assertFailsWith<IllegalStateException> { ClockedScene(BrokenClockedFixture, timeoutSeconds = 5).use { it.start() } }
        assertTrue("failed at start" in e.message!! && "fails on purpose" in e.message!!, e.message)
    }

    @Test
    fun aTestThreadThatDoesNotAnswerTimesOut() {
        val c = ClockedScene(IndeterminateProgressBarsFixture, timeoutSeconds = 1)
        c.start()
        c.close()
        val e = assertFailsWith<IllegalStateException> { c.advanceMs(16) }
        assertTrue("did not answer" in e.message!!, e.message)
    }
}
