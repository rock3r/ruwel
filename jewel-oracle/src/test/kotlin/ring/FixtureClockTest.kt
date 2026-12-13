package ring

import java.io.ByteArrayOutputStream
import java.io.PrintStream
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Issue #690: the capture log says when each fixture starts, and how many snaps it took and how long. */
class FixtureClockTest {
    private fun log(block: () -> Unit): List<String> {
        val buffer = ByteArrayOutputStream()
        val old = System.out
        System.setOut(PrintStream(buffer, true))
        try { block() } finally { System.setOut(old) }
        return buffer.toString().lines().filter { it.isNotEmpty() }
    }

    @Test
    fun eachFixtureGetsOneStartAndOneEndLine() {
        val lines = log {
            // A fixture's scenarios come one after another; each starts the clock again.
            FixtureClock.start("buttons"); FixtureClock.snap(); FixtureClock.snap()
            FixtureClock.start("buttons"); FixtureClock.snap()
            FixtureClock.start("links"); FixtureClock.snap()
            FixtureClock.finish()
            FixtureClock.finish()
        }
        assertEquals(4, lines.size, lines.joinToString("\n"))
        assertTrue(lines[0].startsWith("fixture buttons: start 20"), lines[0])
        assertTrue(Regex("""fixture buttons: 3 snaps in \d+\.\d s""").matches(lines[1]), lines[1])
        assertTrue(lines[2].startsWith("fixture links: start "), lines[2])
        assertTrue(Regex("""fixture links: 1 snaps in \d+\.\d s""").matches(lines[3]), lines[3])
    }
}
