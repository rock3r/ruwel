package ring

import java.awt.image.BufferedImage
import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertSame
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * [settle] is the wait before every on-screen golden. The tab strip's scrollbar fades out 700 ms
 * after a scroll, so a capture at the old fixed 500 ms caught it at a different opacity in each run.
 */
class SettleTest {
    private fun image(w: Int = 4, h: Int = 3, fill: Int = 0xFFFFFFFF.toInt()) =
        BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB).apply { for (x in 0 until w) for (y in 0 until h) setRGB(x, y, fill) }

    @Test
    fun equalImagesAreSettled() = assertTrue(samePixels(image(), image()))

    @Test
    fun oneChangedPixelIsNotSettled() {
        // A fading scrollbar changes a few pixels by a little between two captures.
        val b = image().apply { setRGB(2, 1, 0xFFFEFEFE.toInt()) }
        assertFalse(samePixels(image(), b))
    }

    @Test
    fun differentSizesAreNotSettled() = assertFalse(samePixels(image(4, 3), image(3, 4)))

    /** Frames of a fade that ends: the scrollbar thumb gets lighter, then stays gone. */
    private fun fade(vararg greys: Int) = greys.map { g -> image(fill = (0xFF shl 24) or (g shl 16) or (g shl 8) or g) }

    private class Clock { var ms = 0L }

    private fun run(frames: List<BufferedImage>, timeout: Long = 3000): Triple<BufferedImage, Boolean, Int> {
        val clock = Clock()
        var taken = 0
        val (img, settled) = runBlocking {
            settle({ frames[minOf(taken++, frames.lastIndex)] }, interval = 100, timeout = timeout,
                wait = { clock.ms += it }, now = { clock.ms })
        }
        return Triple(img, settled, taken)
    }

    @Test
    fun waitsUntilAFadeEnds() {
        val frames = fade(0xC2, 0xC7, 0xF0, 0xFF, 0xFF)
        val (img, settled, taken) = run(frames)
        assertTrue(settled)
        // The first capture is mid-fade. The settled one is the last frame of the fade.
        assertSame(frames[4], img)
        assertEquals(5, taken)
    }

    @Test
    fun aStillWindowNeedsTwoCaptures() {
        val frames = fade(0xFF, 0xFF)
        val (img, settled, taken) = run(frames)
        assertTrue(settled)
        assertSame(frames[1], img)
        assertEquals(2, taken)
    }

    @Test
    fun stopsAtTheTimeoutIfTheWindowKeepsChanging() {
        val frames = (0 until 100).map { image(fill = (0xFF shl 24) or it) }
        val (img, settled, taken) = run(frames, timeout = 1000)
        assertFalse(settled)
        // One capture at the start, then one every 100 ms for 1000 ms.
        assertEquals(11, taken)
        assertSame(frames[10], img)
    }

    /**
     * A window whose last change waits for the next frame: the screen shows the stale frame until
     * Skia draws again. Speed search's match highlight did this, one letter behind.
     */
    private class LazyWindow(val stale: BufferedImage, val fresh: BufferedImage) {
        var drawn = false
        fun capture() = if (drawn) fresh else stale
    }

    @Test
    fun drawsANewFrameBeforeTheCaptureThatSettles() {
        val window = LazyWindow(fade(0xC2)[0], fade(0xFF)[0])
        val clock = Clock()
        val (img, settled) = runBlocking {
            settle({ window.capture() }, kick = { window.drawn = true }, interval = 100, timeout = 3000,
                wait = { clock.ms += it }, now = { clock.ms })
        }
        assertTrue(settled)
        assertSame(window.fresh, img)
    }

    @Test
    fun withoutANewFrameTheStaleFrameSettles() {
        // What happened before settle drew frames: the stale frame matched itself.
        val window = LazyWindow(fade(0xC2)[0], fade(0xFF)[0])
        val clock = Clock()
        val (img, settled) = runBlocking {
            settle({ window.capture() }, interval = 100, timeout = 3000, wait = { clock.ms += it }, now = { clock.ms })
        }
        assertTrue(settled)
        assertSame(window.stale, img)
    }

    /** Whether a snap [wait] ms after a scroll shows the scrollbar, when a capture takes [cost] ms and the scrollbar goes after 700 ms. */
    private fun showsTheScrollbar(wait: Long, cost: Long): Boolean {
        val (bar, gone) = fade(0xC2, 0xFF)
        val clock = Clock().apply { ms = wait }
        return runBlocking {
            settle({ (if (clock.ms < 700) bar else gone).also { clock.ms += cost } }, interval = 100, timeout = 3000,
                wait = { clock.ms += it }, now = { clock.ms })
        }.first === bar
    }

    @Test
    fun aWheelStepIsCapturedWhileTheScrollbarShows() {
        // The time a capture takes changes from run to run.
        for (cost in listOf(0L, 50, 100, 150)) assertTrue(showsTheScrollbar(waitAfter("wheel", snap = true), cost), "$cost ms a capture")
    }

    @Test
    fun theWaitOfOtherStepsIsTooLongForTheScrollbar() {
        // What happened before a wheel step had its own wait: the golden depended on the capture's time.
        assertTrue(showsTheScrollbar(waitAfter("click", snap = true), 0))
        assertFalse(showsTheScrollbar(waitAfter("click", snap = true), 150))
    }

    @Test
    fun aScrollbarIsGoneInTheSnapOfTheNextStep() {
        // Two wheel steps, and only the second has a snap: the scrollbar of the first is no longer there, also when the
        // frames that draw its scroll and its end come late.
        for (late in listOf(0L, 100, 300)) {
            assertFalse(showsTheScrollbar(waitAfter("wheel", snap = false) + waitAfter("wheel", snap = true) - late, 0), "$late ms late")
        }
    }
}
