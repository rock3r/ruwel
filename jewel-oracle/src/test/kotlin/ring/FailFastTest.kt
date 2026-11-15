package ring

import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.minutes

class FailFastTest {
    private val previous = Thread.getDefaultUncaughtExceptionHandler()

    @AfterTest
    fun restore() = Thread.setDefaultUncaughtExceptionHandler(previous)

    /** The run that hung: decode threw on the AWT event thread and nothing caught it. */
    @Test
    fun anUncaughtExceptionEndsTheRunWithABadGolden() {
        val code = CompletableFuture<Int>()
        val lines = mutableListOf<String>()
        FailFast.install(exit = { code.complete(it) }, log = { synchronized(lines) { lines += it } })
        Thread { throw IllegalArgumentException("pixel (0, 0) is not opaque (alpha 0)") }.apply { name = "AWT-EventQueue-0"; start() }
        assertEquals(2, code.get(5, TimeUnit.SECONDS))
        val line = synchronized(lines) { lines.single() }
        assertTrue(line.startsWith("bad golden: uncaught java.lang.IllegalArgumentException in thread AWT-EventQueue-0"), line)
        assertTrue("not opaque" in line, line)
    }

    @Test
    fun aRunPastTheLimitEndsWithABadGolden() {
        val code = CompletableFuture<Int>()
        val lines = mutableListOf<String>()
        val dog = FailFast.watchdog(50.milliseconds, exit = { code.complete(it) }, log = { synchronized(lines) { lines += it } })
        assertTrue(dog.isDaemon, "the watchdog must not keep the process alive")
        assertEquals(2, code.get(5, TimeUnit.SECONDS))
        assertTrue(synchronized(lines) { lines.single() }.startsWith("bad golden: the on-screen oracle made no progress for more than"))
    }

    /** A run that recaptures every fixture takes longer than the limit, but keeps making progress. */
    @Test
    fun aRunThatKeepsMakingProgressIsNotCutShort() {
        val code = CompletableFuture<Int>()
        FailFast.watchdog(300.milliseconds, exit = { code.complete(it) }, log = {})
        repeat(10) { Thread.sleep(100); FailFast.progress() } // a second in all, three times the limit
        assertTrue(!code.isDone, "the watchdog ended a run that was making progress")
        assertEquals(2, code.get(5, TimeUnit.SECONDS), "and it ends the run once the progress stops")
    }

    @Test
    fun theLimitComesFromTheSystemProperty() {
        val old = System.getProperty("oracle.timeoutMinutes")
        try {
            System.clearProperty("oracle.timeoutMinutes"); assertEquals(15.minutes, FailFast.limit())
            System.setProperty("oracle.timeoutMinutes", "30"); assertEquals(30.minutes, FailFast.limit())
        } finally { if (old == null) System.clearProperty("oracle.timeoutMinutes") else System.setProperty("oracle.timeoutMinutes", old) }
    }
}
