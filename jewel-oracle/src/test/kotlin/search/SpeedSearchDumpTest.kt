package search

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Ruwel's `cargo test` compares its matcher with the committed corpus, and its port reads the
 * committed character table, so both must stay equal to what this Jewel version and JVM produce.
 */
class SpeedSearchDumpTest {
    private fun committed(path: String): String {
        val f = File("..").resolve(path)
        assertTrue(f.isFile, "${f.path} is missing")
        return f.readText()
    }

    @Test
    fun committedMatchesEqualAFreshDump() =
        assertEquals(matchesText(), committed(MATCHES_PATH), "$MATCHES_PATH differs from a fresh dump. Update it: ./gradlew dumpSpeedSearch")

    @Test
    fun committedCharacterTableEqualsAFreshDump() =
        assertEquals(javaCharsRust(), committed(JAVA_CHARS_PATH), "$JAVA_CHARS_PATH differs from a fresh dump. Update it: ./gradlew dumpSpeedSearch")

    /** The dump is the same twice over, and every option and text takes part. */
    @Test
    fun theDumpIsStableAndCoversEveryOption() {
        assertEquals(matchesText(), matchesText())
        val doc = buildMatchesJson()
        val cases = doc.getValue("cases") as kotlinx.serialization.json.JsonArray
        val options = cases.map { (it as kotlinx.serialization.json.JsonArray)[2].toString().toInt() }.toSet()
        assertEquals(CORPUS_OPTIONS.indices.toSet(), options, "every option matches something")
        assertTrue(cases.size > 1000, "${cases.size} matches")
    }
}
