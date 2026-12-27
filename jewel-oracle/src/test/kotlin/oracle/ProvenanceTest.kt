package oracle

import fixtures.FIXTURES
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue
import kotlinx.serialization.json.*

class ProvenanceTest {
    private val root = repoRoot()

    /** A value from jewel-oracle/jewel.properties, the one place that names the Jewel the oracle runs on. */
    private fun jewelProperty(name: String): String =
        java.util.Properties().apply { File(root, "jewel-oracle/jewel.properties").reader().use { load(it) } }.getProperty(name).orEmpty().trim()

    /** Jewel from Maven Central sits in Gradle's cache; Jewel built from source is a jar named after its Gradle project. */
    @Test
    fun readsTheJewelVersionFromEitherJar() {
        val maven = File("/g/files-2.1/org.jetbrains.jewel/jewel-int-ui-standalone/0.42.0-263.7307.200/abc/jewel-int-ui-standalone-0.42.0-263.7307.200.jar")
        val source = File("/c/platform/jewel/int-ui/int-ui-standalone/build/libs/int-ui-standalone-0.43.0.jar")
        assertEquals("0.42.0-263.7307.200", jewelArtifactVersion(listOf(maven)))
        assertEquals("0.43.0", jewelArtifactVersion(listOf(source)))
        assertEquals(null, jewelArtifactVersion(listOf(File("/c/ui/build/libs/ui-0.43.0.jar"))))
    }

    /** `./run_parity.sh --skip-jewel` checks the oracle's record with tools/provenance.py: both must hash alike. */
    @Test
    fun theOracleHashesItsInputsAsToolsProvenancePyDoes() {
        val p = ProcessBuilder("python3", File(root, "tools/provenance.py").path, "hash", "--files", "--root", root.path)
            .redirectErrorStream(true).start()
        val lines = p.inputStream.bufferedReader().readLines()
        assertEquals(0, p.waitFor(), lines.joinToString("\n"))
        val inputs = oracleInputs(root)
        assertEquals(inputs.map { (path, h) -> "$h  $path" } + combinedHash(inputs), lines)
        assertTrue(inputs.keys.any { it.startsWith("scenarios/") && it.endsWith(".json") }, "scenarios are inputs")
        assertTrue("jewel-oracle/src/main/kotlin/Main.kt" in inputs, "oracle sources are inputs")
    }

    @Test
    fun aChangedScenarioChangesTheHash() {
        val dir = Files.createTempDirectory("prov").toFile()
        File(dir, "scenarios/buttons").mkdirs()
        File(dir, "scenarios/buttons/a.json").writeText("{}")
        File(dir, "scenarios/to_rune_script.py").writeText("# not an oracle input")
        File(dir, "scenarios/buttons/.DS_Store").writeText("hidden")
        val before = oracleInputs(dir)
        assertEquals(listOf("scenarios/buttons/a.json"), before.keys.toList())
        File(dir, "scenarios/buttons/a.json").writeText("{\"steps\":[]}")
        assertNotEquals(combinedHash(before), combinedHash(oracleInputs(dir)))
    }

    @Test
    fun theScenarioDirectoryTheRunReadIsHashedUnderScenarios() {
        val other = Files.createTempDirectory("scenarios").toFile()
        File(root, "scenarios").copyRecursively(other)
        val edited = File(other, "buttons").listFiles { f -> f.extension == "json" }!!.minBy { it.name }
        edited.appendText("\n")
        val canonical = oracleInputs(root)
        val used = oracleInputs(root, other)
        assertEquals(canonical.keys, used.keys)
        assertEquals(setOf("scenarios/buttons/${edited.name}"), canonical.keys.filter { canonical[it] != used[it] }.toSet())
    }

    @Test
    fun theOnScreenOracleRefusesStaleOrMissingHeadlessOutputs() {
        val jewelOut = Files.createTempDirectory("jewel").toFile()
        assertFailsWith<IllegalArgumentException> { requireCurrentHeadlessRun(jewelOut, File(root, "scenarios")) }
        writeProvenance(jewelOut, File(root, "scenarios"), "headless", 2.0, "test", FIXTURES.map { it.name }, buildJsonObject { put("api", "SOFTWARE") })
        requireCurrentHeadlessRun(jewelOut, File(root, "scenarios"))
        // The same headless outputs, against scenarios edited since that run.
        val edited = Files.createTempDirectory("scenarios").toFile()
        File(root, "scenarios").copyRecursively(edited)
        File(edited, "buttons").listFiles { f -> f.extension == "json" }!!.first().appendText("\n")
        val e = assertFailsWith<IllegalArgumentException> { requireCurrentHeadlessRun(jewelOut, edited) }
        assertTrue("stale" in e.message!!, e.message)
    }

    /**
     * A headless run with a fixture filter writes a current record, but the other fixtures' trees
     * stay as an older run wrote them. The on-screen oracle plays every fixture in the registry.
     */
    @Test
    fun theOnScreenOracleRefusesAHeadlessRunThatDidNotWriteEveryFixture() {
        val scenarios = File(root, "scenarios")
        val names = FIXTURES.map { it.name }
        assertTrue(names.size > 1, "the registry has more than one fixture: $names")
        val jewelOut = Files.createTempDirectory("jewel").toFile()
        writeProvenance(jewelOut, scenarios, "headless", 2.0, "test", names.take(1), buildJsonObject { put("api", "SOFTWARE") })
        val e = assertFailsWith<IllegalArgumentException> { requireCurrentHeadlessRun(jewelOut, scenarios) }
        assertTrue("did not write the fixtures ${names.drop(1)}" in e.message!!, e.message)
        writeProvenance(jewelOut, scenarios, "headless", 2.0, "test", names, buildJsonObject { put("api", "SOFTWARE") })
        requireCurrentHeadlessRun(jewelOut, scenarios)
    }

    /**
     * Under Gradle's `test` task, `java.class.path` can name only the test worker's jar. The jars must
     * still be found through the class loader, so the versions and fonts do not depend on it.
     */
    @Test
    fun findsTheJarsWithoutJavaClassPath() {
        val jars = classpathJars(classPath = "")
        assertEquals(jewelProperty("jewel.version"), jewelArtifactVersion(jars))
        assertTrue(!artifactVersion("org.jetbrains.compose.ui", "ui-desktop", jars).isNullOrEmpty(), "Compose version in $jars")
        assertTrue(!artifactVersion("org.jetbrains.skiko", "skiko-awt", jars).isNullOrEmpty(), "Skiko version in $jars")
        assertTrue(fontHashes(jars).keys.any { it.endsWith("fonts/inter/Inter-Regular.ttf") }, "Jewel's Inter is hashed")
    }

    @Test
    fun theStylingDumpWritesItsOwnRecordAndPinsItsFiles() {
        val dir = Files.createTempDirectory("styling").toFile()
        styling.main(arrayOf(dir.path))
        val rec = Json.parseToJsonElement(File(dir, styling.STYLING_PROVENANCE).readText()).jsonObject
        assertEquals("styling", rec["kind"]!!.jsonPrimitive.content)
        assertEquals(combinedHash(oracleInputs(root)), rec["inputs_sha256"]!!.jsonPrimitive.content)
        val outputs = rec["outputs"]!!.jsonObject
        assertEquals(styling.StylingVariant.entries.map { it.fileName }.sorted(), outputs.keys.toList())
        for ((name, h) in outputs) assertEquals(sha256(File(dir, name).readBytes()), h.jsonPrimitive.content)
        assertTrue(!File(dir, "provenance.json").exists(), "the oracle run's record is not the styling dump's")
    }

    @Test
    fun consumedPathsAreRelativeToTheParentOfTheOutputDirectory() {
        val base = Files.createTempDirectory("consumed").toFile()
        val sibling = File(base, "out/jewel/buttons/normal.tree.json").apply { parentFile.mkdirs(); writeText("{}") }
        val elsewhere = File(base, "reference/jewel/buttons/normal.tree.json").apply { parentFile.mkdirs(); writeText("{}") }
        val consumed = consumedFiles(File(base, "out/jewel_screen_a"), listOf(sibling, elsewhere))
        assertEquals(listOf("jewel/buttons/normal.tree.json", "../reference/jewel/buttons/normal.tree.json"), consumed.keys.toList())
        assertEquals(sha256("{}".toByteArray()), consumed.values.first())
    }

    @Test
    fun writesTheRecord() {
        val dir = Files.createTempDirectory("prov").toFile()
        writeProvenance(dir, File(root, "scenarios"), "headless", 2.0, "test", listOf("buttons"), buildJsonObject { put("api", "SOFTWARE") })
        val rec = Json.parseToJsonElement(File(dir, "provenance.json").readText()).jsonObject
        val versions = rec["versions"]!!.jsonObject
        assertEquals(jewelProperty("jewel.version"), versions["jewel"]!!.jsonPrimitive.content)
        // The commit Jewel was built from, as jewel.properties names it; null in Maven mode.
        assertEquals(jewelProperty("jewel.source.commit").ifEmpty { null }, versions["jewel_source"]!!.jsonPrimitive.contentOrNull)
        assertTrue(versions["compose"]!!.jsonPrimitive.content.isNotEmpty())
        assertEquals(combinedHash(oracleInputs(root)), rec["inputs_sha256"]!!.jsonPrimitive.content)
        assertEquals(2.0, rec["display"]!!.jsonObject["scale"]!!.jsonPrimitive.double)
        assertTrue(rec["fonts"]!!.jsonObject.keys.any { it.endsWith("fonts/inter/Inter-Regular.ttf") }, "Jewel's Inter is hashed")
        for (k in listOf("time", "git", "jdk", "os", "renderer", "fixtures", "scenario_root", "consumed")) assertTrue(k in rec, "has $k")
        assertTrue("icc_sha256" !in rec["display"]!!.jsonObject, "only the on-screen oracle records a screen profile")
        assertTrue("scrollbars" !in rec, "only the on-screen oracle records the scrollbar settings")
    }

    /** The on-screen record holds the screen profile, which the golden cache key holds too (#190). */
    @Test
    fun theOnScreenRecordHoldsTheScreenProfileAndTheOs() {
        val dir = Files.createTempDirectory("prov").toFile()
        writeProvenance(dir, File(root, "scenarios"), "on_screen", 2.0, "test", listOf("buttons"), buildJsonObject { put("api", "METAL") },
            iccSha256 = "ab".repeat(32), scrollbars = scrollbarsRecord())
        val rec = Json.parseToJsonElement(File(dir, "provenance.json").readText()).jsonObject
        assertEquals("ab".repeat(32), rec["display"]!!.jsonObject["icc_sha256"]!!.jsonPrimitive.content)
        assertEquals(osRecord(), rec["os"])
        assertEquals(scrollbarsRecord(), rec["scrollbars"])
    }

    /** macOS writes a display's profile again with a new date: that must not capture every fixture again. */
    @Test
    fun theProfileHashLeavesOutOnlyTheDateAndTheId() {
        val profile = ByteArray(528) { (it % 251).toByte() }
        fun changed(at: Int) = iccSha256(profile.copyOf().also { it[at] = (it[at] + 1).toByte() })
        val hash = iccSha256(profile)
        for (at in (24..35) + (84..99)) assertEquals(hash, changed(at), "byte $at is the date or the ID")
        for (at in listOf(0, 23, 36, 83, 100, 127, 128, 527)) assertNotEquals(hash, changed(at), "byte $at is part of the profile")
        assertEquals(sha256(ByteArray(100)), iccSha256(ByteArray(100)), "too short for a header: hashed as it is")
    }

    /** The scrollbar settings that the golden cache key holds (#199): two booleans, read through Jewel. */
    @Test
    fun theScrollbarsRecordHoldsTheTwoSettings() {
        val rec = scrollbarsRecord()
        assertEquals(setOf("overlay", "jump_to_spot"), rec.keys)
        for (k in rec.keys) assertTrue(rec[k]!!.jsonPrimitive.booleanOrNull != null, "$k is a boolean")
    }
}
