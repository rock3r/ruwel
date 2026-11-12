package ring

import java.awt.event.MouseAdapter
import java.awt.event.MouseEvent
import javax.swing.JPanel
import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals

/** The AWT events the on-screen oracle's synthetic mouse sends, as a real mouse sends them. */
class SyntheticMouseTest {
    private fun events(block: suspend Synthetic.() -> Unit): List<String> {
        val panel = JPanel().apply { setSize(100, 100) }
        val seen = mutableListOf<String>()
        val listener = object : MouseAdapter() {
            override fun mouseMoved(e: MouseEvent) { seen += "moved ${e.x},${e.y}" }
            override fun mouseDragged(e: MouseEvent) { seen += "dragged ${e.x},${e.y}" }
            override fun mousePressed(e: MouseEvent) { seen += "pressed" }
            override fun mouseReleased(e: MouseEvent) { seen += "released" }
            override fun mouseClicked(e: MouseEvent) { seen += "clicked" }
        }
        panel.addMouseListener(listener); panel.addMouseMotionListener(listener)
        runBlocking { Synthetic(panel).block() }
        return seen
    }

    /**
     * A click where the pointer rests sends no drag. Compose would pass a drag that does not move on
     * as an event of type Unknown, which reaches the control under the pointer as a press once a
     * popup that the press closed is gone, so the release would click it (#233).
     */
    @Test
    fun aClickInPlaceSendsNoDrag() {
        assertEquals(listOf("moved 10,10", "pressed", "released", "clicked"), events { down(10, 10); up(10, 10) })
    }

    @Test
    fun aPressThatMovesDrags() {
        assertEquals(listOf("moved 10,10", "pressed", "dragged 20,10", "released"), events { down(10, 10); up(20, 10) })
    }
}
