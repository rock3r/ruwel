package ring

import java.awt.EventQueue
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

/**
 * The on-screen oracle's synthetic events run as AWT events of their own (#192): never inside the
 * frame that asks for them, which on screen is a flush of Compose's coroutine dispatcher.
 */
class OwnEdtEventTest {
    /** A coroutine dispatcher on AWT's event thread, which on screen runs Compose's flushes. */
    private val edt = java.util.concurrent.Executor { EventQueue.invokeLater(it) }.asCoroutineDispatcher()

    @Test
    fun theDispatchRunsAfterTheCallersEventHasEnded() = runBlocking(edt) {
        var insideCaller = true
        var seenInsideCaller: Boolean? = null
        // UNDISPATCHED: the call starts in this frame, as the step loop's calls start in a flush.
        val job = launch(start = CoroutineStart.UNDISPATCHED) { onOwnEdtEvent { seenInsideCaller = insideCaller } }
        insideCaller = false
        job.join()
        assertEquals(false, seenInsideCaller, "a dispatch inside the caller's frame could re-enter Compose's flush")
    }

    @Test
    fun theDispatchesRunInOrderOnTheEventThreadAndReturnTheirResult() = runBlocking(edt) {
        val order = mutableListOf<Int>()
        for (i in 1..3) assertEquals(i * 10, onOwnEdtEvent { assertTrue(EventQueue.isDispatchThread()); order += i; i * 10 })
        assertEquals(listOf(1, 2, 3), order)
    }

    @Test
    fun aFailingDispatchThrowsAtTheCaller() {
        assertFailsWith<IllegalStateException> {
            runBlocking { withContext(edt) { onOwnEdtEvent { error("no target") } } }
        }
    }
}
