package ring

import kotlin.time.Duration
import kotlin.time.Duration.Companion.minutes

/**
 * Makes the on-screen oracle end instead of hanging with its window on screen.
 *
 * Every failure the oracle expects prints "bad golden" and exits with code 2. An exception it does
 * not expect (a capture that returns a transparent pixel, an I/O error) ends only the coroutine of
 * the current window: the next window never opens, the process never exits, and the window stays
 * on the desktop. [install] turns such an exception into "bad golden" and exit code 2 (and
 * [windowExceptionHandlerFactory] does the same for an exception Compose catches in a window), and
 * [watchdog] ends a run that makes no progress for far longer than one capture should take: each
 * capture calls [progress]. A run that recaptures every fixture is long but keeps making progress,
 * so it is not cut short; a stuck window stops the captures, so it is.
 */
object FailFast {
    /** When the run last made progress, in [System.nanoTime] units. */
    @Volatile private var lastProgress = System.nanoTime()

    /** Marks progress, such as a capture done: the watchdog's limit runs from the last one. */
    fun progress() { lastProgress = System.nanoTime() }

    /** The watchdog's limit in minutes, from the system property `oracle.timeoutMinutes`. */
    fun limit(): Duration = (System.getProperty("oracle.timeoutMinutes")?.toLongOrNull() ?: 15L).minutes

    /** Exits with "bad golden" when any thread, the AWT event thread included, throws an exception that nothing catches. */
    fun install(exit: (Int) -> Unit = { kotlin.system.exitProcess(it) }, log: (String) -> Unit = System.err::println) {
        Thread.setDefaultUncaughtExceptionHandler { thread, e -> fail(thread, e, exit, log) }
    }

    /** Prints [e] as "bad golden" and exits with code 2. */
    fun fail(thread: Thread, e: Throwable, exit: (Int) -> Unit = { kotlin.system.exitProcess(it) }, log: (String) -> Unit = System.err::println) {
        log("bad golden: uncaught ${e::class.qualifiedName} in thread ${thread.name}: ${e.message}")
        e.printStackTrace()
        exit(2)
    }

    /**
     * Compose's window exception handler. Compose's default one shows a modal error dialog, which
     * stays on screen; this one ends the run with "bad golden" instead.
     */
    @OptIn(androidx.compose.ui.ExperimentalComposeUiApi::class)
    val windowExceptionHandlerFactory = androidx.compose.ui.window.WindowExceptionHandlerFactory {
        androidx.compose.ui.window.WindowExceptionHandler { e -> fail(Thread.currentThread(), e) }
    }

    /**
     * Exits with "bad golden" if the run makes no [progress] for [limit]. The thread is a daemon, so
     * it never keeps the process alive.
     */
    fun watchdog(limit: Duration = limit(), exit: (Int) -> Unit = { kotlin.system.exitProcess(it) }, log: (String) -> Unit = System.err::println): Thread {
        progress()
        return Thread({
            while (true) {
                val left = limit.inWholeNanoseconds - (System.nanoTime() - lastProgress)
                if (left <= 0) break
                try { Thread.sleep(left / 1_000_000 + 1) } catch (_: InterruptedException) { return@Thread }
            }
            log("bad golden: the on-screen oracle made no progress for more than $limit; a window is stuck (set oracle.timeoutMinutes to change the limit)")
            exit(2)
        }, "oracle-watchdog").apply { isDaemon = true; start() }
    }
}
