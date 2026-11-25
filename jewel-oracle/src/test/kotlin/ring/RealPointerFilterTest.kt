package ring

import java.awt.EventQueue
import java.awt.Toolkit
import java.awt.event.MouseAdapter
import java.awt.event.MouseEvent
import javax.swing.JPanel
import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * The real pointer does not reach the oracle's windows (#619): a mouse event that AWT delivers
 * through its event queue, as it delivers the real pointer's, is dropped. The oracle's synthetic
 * events still arrive, and other events still run.
 */
class RealPointerFilterTest {
    @Test
    fun aRealExitIsDroppedAndTheSyntheticPointerStillArrives() {
        val panel = JPanel().apply { setSize(100, 100) }
        val seen = mutableListOf<String>()
        val listener = object : MouseAdapter() {
            override fun mouseEntered(e: MouseEvent) { seen += "entered" }
            override fun mouseExited(e: MouseEvent) { seen += "exited" }
            override fun mouseMoved(e: MouseEvent) { seen += "moved" }
            override fun mousePressed(e: MouseEvent) { seen += "pressed" }
        }
        panel.addMouseListener(listener); panel.addMouseMotionListener(listener)
        val filter = RealPointerFilter.install()
        try {
            val queue = Toolkit.getDefaultToolkit().systemEventQueue
            fun real(id: Int) = queue.postEvent(MouseEvent(panel, id, 0L, 0, 50, 50, 0, false, MouseEvent.NOBUTTON))
            real(MouseEvent.MOUSE_EXITED)
            real(MouseEvent.MOUSE_MOVED)
            real(MouseEvent.MOUSE_PRESSED)
            var ran = false
            EventQueue.invokeAndWait { ran = true }
            assertEquals(true, ran, "other events still run")
            assertEquals(emptyList(), seen, "the real pointer's events are dropped")
            assertEquals(3, filter.dropped)
            runBlocking { Synthetic(panel).move(10, 10) }
            assertEquals(listOf("moved"), seen, "the oracle's synthetic pointer still arrives")
        } finally {
            filter.uninstall()
        }
    }

    /**
     * The probe the oracle runs before each snap: a real-style exit for the component under the
     * synthetic pointer. Through the filter it is dropped and counted; without it, the component
     * sees the exit, which is how Jewel lost a hover in the nightly (real_popup_open, 2026-11-25).
     */
    @Test
    fun theProbeExitIsDroppedByTheFilterAndSeenWithoutIt() {
        fun exits(post: (Synthetic, (MouseEvent) -> Unit) -> Unit, filter: RealPointerFilter?): List<String> {
            val panel = JPanel().apply { setSize(100, 100) }
            val seen = mutableListOf<String>()
            panel.addMouseListener(object : MouseAdapter() { override fun mouseExited(e: MouseEvent) { seen += "exited" } })
            val input = Synthetic(panel)
            runBlocking { input.move(10, 10) }
            post(input, filter?.let { it::probe } ?: Toolkit.getDefaultToolkit().systemEventQueue::postEvent)
            return seen
        }
        val post = { input: Synthetic, to: (MouseEvent) -> Unit -> runBlocking { assertEquals(true, input.postRealExit(to)) } }
        assertEquals(listOf("exited"), exits(post, null), "without the filter, the real exit reaches the component")
        val filter = RealPointerFilter.install()
        try {
            assertEquals(emptyList(), exits(post, filter))
            assertEquals(1, filter.dropped)
        } finally {
            filter.uninstall()
        }
    }
}
