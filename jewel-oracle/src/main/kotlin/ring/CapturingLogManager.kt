// Captures the SVG that Jewel's ResourcePainterProvider patches before drawing it. Jewel logs the
// patched bytes only at trace level, and its java.util.logging fallback resets each logger to FINE,
// which drops trace. This LogManager hands Jewel a logger that keeps those two messages instead.
// rasterEvidence installs it with -Djava.util.logging.manager=ring.CapturingLogManager.
package ring

import java.util.concurrent.CopyOnWriteArrayList
import java.util.logging.Level
import java.util.logging.LogManager
import java.util.logging.Logger

/** The captured "Patched SVG" and "Loading icon" messages, in the order Jewel logged them. */
object CapturedPainterLog {
    val messages = CopyOnWriteArrayList<String>()
}

class CapturingLogManager : LogManager() {
    override fun getLogger(name: String): Logger? {
        super.getLogger(name)?.let { return it }
        if (!name.endsWith("ResourcePainterProvider")) return null
        val logger = CapturingLogger(name)
        addLogger(logger)
        return super.getLogger(name)
    }
}

private class CapturingLogger(name: String) : Logger(name, null) {
    override fun setLevel(newLevel: Level?) {}
    override fun isLoggable(level: Level?): Boolean = true
    override fun log(level: Level?, msg: String?, thrown: Throwable?) {
        if (msg != null && (msg.startsWith("Patched SVG") || msg.startsWith("Loading icon"))) CapturedPainterLog.messages += msg
    }
}
