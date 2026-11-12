// Synthetic input as its own AWT event (#192). The on-screen oracle plays a scenario's steps in a
// LaunchedEffect, which runs on Compose's FlushCoroutineDispatcher, inside one of its flushes. A
// synthetic AWT event dispatched there goes straight to Compose: ComposeScene.sendKeyEvent and
// sendPointerEvent end with performTrampolineDispatch, which flushes the same dispatcher again,
// inside the flush that is running. The inner flush changes the task list the outer one is reading,
// and the outer one then throws ConcurrentModificationException, or resumes a continuation that has
// already completed (the ClassCastException of #192). A real event never arrives inside a flush:
// AWT delivers it as an event of its own. onOwnEdtEvent does the same for the oracle's events.
package ring

import java.awt.EventQueue
import kotlinx.coroutines.suspendCancellableCoroutine

/**
 * Runs [dispatch] as an event of its own on AWT's event dispatch thread, after the events already
 * queued, and returns once it ran, with its result or its exception. The caller's frame, and any
 * Compose flush it runs in, has ended by then.
 */
internal suspend fun <T> onOwnEdtEvent(dispatch: () -> T): T = suspendCancellableCoroutine { cont ->
    EventQueue.invokeLater { cont.resumeWith(runCatching(dispatch)) }
}
