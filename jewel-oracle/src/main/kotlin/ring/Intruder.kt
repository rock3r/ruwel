// A small window of a separate app that comes to the front, as when a person switches to another
// app during an on-screen run. Tests use it to check that the oracle takes the front back (issue
// #88): OnScreenOracleTest, and the on-screen oracle in interference mode (Interference below,
// `./run_parity.sh --interfere`).
//
// Usage: IntruderKt <x> <y> <lifetime ms>. Shows a 40 pt orange window there, prints "front" once
// its window has the focus, and exits after the lifetime or when its standard input closes.
package ring

import java.awt.Color
import java.awt.Frame
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread

fun main(args: Array<String>) {
    val frame = Frame("ruwel intruder").apply {
        isUndecorated = true; isAlwaysOnTop = true; background = Color.ORANGE
        setBounds(args[0].toInt(), args[1].toInt(), 40, 40)
        isVisible = true
    }
    frame.toFront()
    thread(isDaemon = true) { System.`in`.read(); kotlin.system.exitProcess(0) }
    val end = System.currentTimeMillis() + args[2].toLong()
    var reported = false
    while (System.currentTimeMillis() < end) {
        if (!reported && frame.isFocused) { reported = true; println("front"); System.out.flush() }
        Thread.sleep(50)
    }
    kotlin.system.exitProcess(0)
}

/** Starts and stops intruder apps (see [main] above) from the oracle or a test. */
class Intruders {
    private val running = java.util.Collections.synchronizedList(mutableListOf<Process>())
    private val hook = Thread { stopAll() }.also { Runtime.getRuntime().addShutdownHook(it) }

    /**
     * Starts an intruder at ([x], [y]) that lives [lifetimeMs]. With [waitForFront], waits up to 5 s
     * until its window has the focus, and returns whether it got it.
     */
    fun start(x: Int, y: Int, lifetimeMs: Long, waitForFront: Boolean): Boolean {
        val javaBin = ProcessHandle.current().info().command().orElse("java")
        val p = ProcessBuilder(javaBin,"-cp", System.getProperty("java.class.path"), "ring.IntruderKt", "$x", "$y", "$lifetimeMs")
            .redirectError(ProcessBuilder.Redirect.DISCARD).start()
        running += p
        if (!waitForFront) return true
        val line = java.util.concurrent.CompletableFuture.supplyAsync { p.inputStream.bufferedReader().readLine() }
        return runCatching { line.get(5, TimeUnit.SECONDS) == "front" }.getOrDefault(false)
    }

    /** Stops every intruder still running. */
    fun stopAll() {
        val all = synchronized(running) { running.toList().also { running.clear() } }
        all.forEach { p -> runCatching { p.outputStream.close() }; if (!p.waitFor(2, TimeUnit.SECONDS)) p.destroyForcibly() }
    }

    fun dispose() { stopAll(); runCatching { Runtime.getRuntime().removeShutdownHook(hook) } }
}
