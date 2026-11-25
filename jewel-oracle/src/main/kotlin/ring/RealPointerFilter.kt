// The on-screen oracle owns the pointer of its windows (#619). Its input is synthetic: Synthetic
// (OnScreenOracle.kt) dispatches each mouse event straight to a component with
// Component.dispatchEvent. The real pointer must not reach the same windows. AWT delivers every
// real pointer event through its event queue, and so did the oracle before this filter:
//
// - a person who moves the mouse across the oracle window sent MOUSE_ENTERED, MOUSE_MOVED and
//   MOUSE_EXITED to Compose (seen on a desktop on 2026-11-25, with the real cursor crossing the
//   popup_submenus window);
// - in the nightly's run with real focus changes, Jewel lost a hover the synthetic pointer gave
//   (real_popup_open, 2026-11-25) and closed a menu once more than the headless run
//   (real_submenus_inactive_window, 2026-11-24). A real exit or press at that moment does both.
//
// The filter is an EventQueue pushed on AWT's queue: it drops every mouse event that comes through
// the queue. The oracle's own events never go through the queue, so they are not affected.
package ring

import java.awt.AWTEvent
import java.awt.EventQueue
import java.awt.Toolkit
import java.awt.event.MouseEvent

/** Drops every real pointer event (all [MouseEvent]s, wheel events too) before AWT dispatches it. */
internal class RealPointerFilter private constructor() : EventQueue() {
    /** How many real pointer events the filter dropped. */
    @Volatile var dropped = 0
        private set

    /** The oracle's own probes: real-style events it posts to check the filter, dropped without a log line. */
    private val probes = java.util.Collections.newSetFromMap(java.util.IdentityHashMap<AWTEvent, Boolean>())

    /** Posts [event] through AWT's queue as the real pointer's events arrive; the filter must drop it. */
    fun probe(event: MouseEvent) {
        synchronized(probes) { probes += event }
        postEvent(event)
    }

    override fun dispatchEvent(event: AWTEvent) {
        if (event is MouseEvent) {
            dropped++
            if (synchronized(probes) { probes.remove(event) }) return
            // Presses, releases and crossings change what Jewel shows; a move alone floods the log.
            if (event.id != MouseEvent.MOUSE_MOVED && event.id != MouseEvent.MOUSE_DRAGGED && event.id != MouseEvent.MOUSE_WHEEL)
                println("real pointer event dropped: ${event.paramString().substringBefore(",absolute")}")
            return
        }
        super.dispatchEvent(event)
    }

    /** Puts AWT's own queue back. */
    fun uninstall() = pop()

    companion object {
        /** Pushes the filter on AWT's event queue; every later event goes through it. */
        fun install(): RealPointerFilter = RealPointerFilter().also { Toolkit.getDefaultToolkit().systemEventQueue.push(it) }
    }
}
