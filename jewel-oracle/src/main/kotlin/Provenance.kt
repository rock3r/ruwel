// Provenance of an oracle run: which inputs and which machine made a set of Jewel outputs.
// Every oracle run writes <out>/provenance.json. `./run_parity.sh --skip-jewel` reads it back with
// tools/provenance.py, which hashes the inputs by the same rules and fails if they changed.
@file:OptIn(org.jetbrains.jewel.foundation.InternalJewelApi::class)

package oracle

import fixtures.FIXTURES
import java.io.File
import java.net.URI
import java.net.URL
import java.security.MessageDigest
import java.time.Instant
import java.time.temporal.ChronoUnit
import java.util.jar.JarFile
import kotlinx.serialization.json.*

/**
 * The files that decide what the oracle writes: (path relative to the repository root, file suffix
 * a directory keeps, or null for every file). Keep in step with ORACLE_INPUTS in tools/provenance.py.
 */
val ORACLE_INPUTS = listOf(
    "jewel-oracle/build.gradle.kts" to null,
    "jewel-oracle/settings.gradle.kts" to null,
    // Which Jewel: the version, and the source commit when Jewel is built from source.
    "jewel-oracle/jewel.properties" to null,
    "jewel-oracle/gradle.properties" to null,
    "jewel-oracle/gradle/wrapper/gradle-wrapper.properties" to null,
    "jewel-oracle/src/main" to null,
    "scenarios" to ".json",
    // Images the fixtures load from the classpath (build.gradle.kts adds assets/ as resources).
    "assets" to null,
)

/** The repository root: set by Gradle (`oracle.repoRoot`), else the parent of the working directory. */
fun repoRoot(): File =
    File(System.getProperty("oracle.repoRoot") ?: File(System.getProperty("user.dir")).absoluteFile.parent).absoluteFile

private fun hex(bytes: ByteArray) = bytes.joinToString("") { "%02x".format(it) }
fun sha256(bytes: ByteArray): String = hex(MessageDigest.getInstance("SHA-256").digest(bytes))

/**
 * The sha256 of an ICC profile without its creation date (header bytes 24 to 35) and its profile ID (bytes 84 to 99, an
 * MD5 that a profile may leave at zero). macOS writes a display's profile again, with a new date and the same colours,
 * when the display connects again. The date changes no pixel, so it must not change a golden's cache key.
 */
fun iccSha256(icc: ByteArray): String {
    val b = icc.copyOf()
    if (b.size >= 128) { b.fill(0, 24, 36); b.fill(0, 84, 100) }
    return sha256(b)
}

/**
 * Relative path to sha256 of every oracle input, sorted by path. Hidden files are skipped.
 * [scenarioRoot] is the scenario directory the run read; its files are listed under `scenarios/`,
 * so a run on other scenarios records their content, and the check against the repository's
 * scenarios fails where they differ.
 */
fun oracleInputs(root: File = repoRoot(), scenarioRoot: File = File(root, "scenarios")): Map<String, String> {
    val out = sortedMapOf<String, String>()
    for ((rel, suffix) in ORACLE_INPUTS) {
        val p = if (rel == "scenarios") scenarioRoot else File(root, rel)
        if (p.isFile) out[rel] = sha256(p.readBytes())
        else if (p.isDirectory) p.walkTopDown()
            .onEnter { it == p || !it.name.startsWith(".") }
            .filter { it.isFile && !it.name.startsWith(".") && (suffix == null || it.name.endsWith(suffix)) }
            .forEach { out["$rel/${it.relativeTo(p).invariantSeparatorsPath}"] = sha256(it.readBytes()) }
    }
    return out
}

/** One hash for all inputs: the sha256 of `sha256sum`-style lines, sorted by path. */
fun combinedHash(inputs: Map<String, String>): String =
    sha256(inputs.toSortedMap().entries.joinToString("") { (p, h) -> "$h  $p\n" }.toByteArray())

private fun git(root: File, vararg args: String): String? = runCatching {
    val p = ProcessBuilder("git", "-C", root.path, *args).redirectErrorStream(false).start()
    val text = p.inputStream.bufferedReader().readText().trim()
    if (p.waitFor() == 0) text else null
}.getOrNull()

/**
 * Classes whose jars the record must find: Jewel's Int UI standalone (it also holds the fonts),
 * Compose `ui-desktop` and Skiko.
 */
private val ANCHOR_CLASSES = listOf(
    "org.jetbrains.jewel.intui.standalone.IntUiTypography",
    "androidx.compose.ui.Modifier",
    "org.jetbrains.skiko.SkiaLayer",
)

private object Anchor

/** The jar that holds a resource URL (`jar:file:/a/b.jar!/x`), or null for other URLs. */
private fun jarOf(url: URL): File? =
    if (url.protocol != "jar") null else runCatching { File(URI(url.path.substringBefore("!/"))) }.getOrNull()

/**
 * Jars on the runtime classpath. `java.class.path` alone is not enough: under Gradle's `test` task
 * it can name only the test worker's own jar. So the jars are also found through the class loader:
 * the jars of [ANCHOR_CLASSES], and every jar with a `META-INF/MANIFEST.MF`. [classPath] is the
 * value of `java.class.path`; tests pass an empty one.
 */
internal fun classpathJars(classPath: String = System.getProperty("java.class.path").orEmpty()): List<File> {
    val loader = Anchor::class.java.classLoader
    val found = linkedSetOf<File>()
    classPath.split(File.pathSeparator).filter { it.isNotEmpty() }.mapTo(found) { File(it).absoluteFile }
    for (name in ANCHOR_CLASSES) runCatching {
        Class.forName(name, false, loader).protectionDomain?.codeSource?.location?.toURI()?.let { found += File(it).absoluteFile }
    }
    runCatching { loader.getResources("META-INF/MANIFEST.MF").toList().mapNotNullTo(found, ::jarOf) }
    return found.filter { it.isFile && it.name.endsWith(".jar") }
}

/**
 * The version of an artifact on the classpath, read from Gradle's cache layout
 * (.../<group>/<artifact>/<version>/<hash>/<artifact>-<version>.jar), else from the file name.
 */
internal fun artifactVersion(group: String, artifact: String, jars: List<File> = classpathJars()): String? {
    for (jar in jars) {
        val parts = jar.absolutePath.split(File.separator)
        val i = parts.indexOf(group)
        if (i >= 0 && parts.getOrNull(i + 1) == artifact) return parts.getOrNull(i + 2)
    }
    return jars.firstNotNullOfOrNull { Regex("^${Regex.escape(artifact)}-(\\d[^/]*)\\.jar$").find(it.name)?.groupValues?.get(1) }
}

/**
 * The version of Jewel's Int UI standalone on the classpath: from Maven Central, a jar named
 * `jewel-int-ui-standalone-<version>.jar`; built from source (an included build), a jar named after
 * its Gradle project, `int-ui-standalone-<version>.jar`.
 */
internal fun jewelArtifactVersion(jars: List<File> = classpathJars()): String? =
    artifactVersion("org.jetbrains.jewel", "jewel-int-ui-standalone", jars)
        ?: jars.firstNotNullOfOrNull { Regex("^int-ui-standalone-(\\d[^/]*)\\.jar$").find(it.name)?.groupValues?.get(1) }

/**
 * The intellij-community commit that Jewel was built from: Gradle passes it from
 * jewel-oracle/jewel.properties as `oracle.jewelSourceCommit`. Null in Maven mode, where it is empty.
 */
fun jewelSourceCommit(): String? = System.getProperty("oracle.jewelSourceCommit")?.trim()?.takeIf { it.isNotEmpty() }

/**
 * The Jewel and Compose on this classpath, for the header of a finding's evidence file:
 * "Jewel 0.43.0 built from intellij-community 38b420a718f5, Compose 1.13.0-beta01".
 */
fun jewelAndComposeVersions(jars: List<File> = classpathJars()): String {
    val source = jewelSourceCommit()?.let { " built from intellij-community ${it.take(12)}" }.orEmpty()
    return "Jewel ${jewelArtifactVersion(jars) ?: "?"}$source, Compose ${artifactVersion("org.jetbrains.compose.ui", "ui-desktop", jars) ?: "?"}"
}

/** sha256 of every font file bundled in a classpath jar, such as Jewel's Inter (/fonts/inter/). */
internal fun fontHashes(jars: List<File> = classpathJars()): Map<String, String> {
    val out = sortedMapOf<String, String>()
    for (jar in jars) runCatching {
        JarFile(jar).use { jf ->
            for (e in jf.entries()) {
                val n = e.name.lowercase()
                if (!e.isDirectory && (n.endsWith(".ttf") || n.endsWith(".otf") || n.endsWith(".ttc"))) {
                    out["${jar.name}!/${e.name}"] = sha256(jf.getInputStream(e).readBytes())
                }
            }
        }
    }
    return out
}

/**
 * Writes <out>/provenance.json. [scenarioRoot] is the scenario directory the run read; [kind] is
 * "headless" (the test runner) or "on_screen"; [fixtures] are the fixtures the run wrote (the check
 * refuses fixture outputs a run did not write); [scale] and [renderer] say how the pixels were made.
 * [consumed] are other oracle outputs the run read (path relative to the parent of [out], sha256),
 * and [outputs] are files the run wrote in [out] that the check should pin: the check fails if
 * either changed after the run. [fileName] names the record, for a second record in the same [out].
 * [observationEntries] are, by fixture, the behaviour entries the on-screen observation check read.
 */
fun writeProvenance(out: File, scenarioRoot: File, kind: String, scale: Double?, scaleSource: String, fixtures: List<String>, renderer: JsonObject,
                    consumed: Map<String, String> = emptyMap(), outputs: List<File> = emptyList(), fileName: String = "provenance.json",
                    iccSha256: String? = null, scrollbars: JsonObject? = null, observationEntries: JsonObject? = null,
                    popups: JsonObject? = null) {
    val root = repoRoot()
    val inputs = oracleInputs(root, scenarioRoot)
    val dirty = git(root, "status", "--porcelain", "--", *ORACLE_INPUTS.map { it.first }.toTypedArray())
    val record = buildJsonObject {
        put("side", "jewel")
        put("kind", kind)
        put("time", Instant.now().truncatedTo(ChronoUnit.SECONDS).toString())
        putJsonArray("fixtures") { fixtures.forEach { add(it) } }
        putJsonObject("versions") {
            put("jewel", jewelArtifactVersion())
            // The intellij-community commit that Jewel was built from (jewel-oracle/jewel.properties),
            // or null when Jewel came from Maven Central.
            put("jewel_source", jewelSourceCommit())
            put("compose", artifactVersion("org.jetbrains.compose.ui", "ui-desktop"))
            put("skiko", artifactVersion("org.jetbrains.skiko", "skiko-awt"))
            put("kotlin_stdlib", KotlinVersion.CURRENT.toString())
        }
        putJsonObject("git") {
            put("commit", git(root, "rev-parse", "HEAD"))
            put("dirty", dirty?.let { it.isNotEmpty() })
        }
        put("scenario_root", scenarioRoot.absoluteFile.normalize().path)
        put("inputs_sha256", combinedHash(inputs))
        putJsonObject("inputs") { inputs.forEach { (p, h) -> put(p, h) } }
        putJsonObject("jdk") {
            put("version", System.getProperty("java.runtime.version") ?: System.getProperty("java.version"))
            put("vendor", System.getProperty("java.vendor"))
            put("vm", System.getProperty("java.vm.name"))
        }
        put("os", osRecord())
        putJsonObject("display") {
            put("scale", scale); put("source", scaleSource)
            // The on-screen oracle: the sha256 of the screen's ICC profile, which the goldens carry, without its date ([iccSha256]).
            if (iccSha256 != null) put("icc_sha256", iccSha256)
        }
        put("renderer", renderer)
        // The on-screen oracle: the system scrollbar settings that its Jewel theme follows.
        if (scrollbars != null) put("scrollbars", scrollbars)
        // How Jewel drew its popups (#388): native windows or in the window, and what drew them.
        if (popups != null) put("popups", popups)
        putJsonObject("fonts") { fontHashes().forEach { (p, h) -> put(p, h) } }
        putJsonObject("consumed") { consumed.toSortedMap().forEach { (p, h) -> put(p, h) } }
        // The on-screen oracle: by fixture, the behaviour entries its observation check read (#210).
        if (observationEntries != null) put("observation_entries", observationEntries)
        putJsonObject("outputs") { outputs.sortedBy { it.name }.forEach { put(it.relativeTo(out).invariantSeparatorsPath, sha256(it.readBytes())) } }
    }
    out.mkdirs()
    File(out, fileName).writeText(Json { prettyPrint = true }.encodeToString(JsonObject.serializer(), record) + "\n")
}

/** The `os` of a record: the OS name, version and architecture of this machine. */
fun osRecord(): JsonObject = buildJsonObject {
    put("name", System.getProperty("os.name"))
    put("version", System.getProperty("os.version"))
    put("arch", System.getProperty("os.arch"))
}

/**
 * The `scrollbars` of a record: the two macOS settings that Jewel's standalone theme reads for
 * `JewelTheme.scrollbarStyle`. `overlay` is "Show scroll bars" resolved by the system (the preferred
 * scroller style, which can depend on the pointing device): true when the scroll bars show only
 * while scrolling. `jump_to_spot` is "Click in the scroll bar to": true for "Jump to the spot that's
 * clicked", false for "Jump to the next page". The values come from Jewel's own helper
 * (ScrollbarHelper), so they are the values that Jewel uses; on other systems the helper returns
 * Jewel's defaults (always visible, jump to spot).
 */
fun scrollbarsRecord(): JsonObject {
    val helper = org.jetbrains.jewel.intui.standalone.ScrollbarHelper
    return buildJsonObject {
        put("overlay", helper.scrollbarVisibilityStyle is org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility.WhenScrolling)
        put("jump_to_spot", helper.trackClickBehavior == org.jetbrains.jewel.ui.component.styling.TrackClickBehavior.JumpToSpot)
    }
}

/**
 * Fails unless [jewelOut] holds a headless run made from the current oracle inputs that wrote every
 * fixture in [fixtures] (by default, every fixture in the registry). The on-screen oracle takes
 * control positions from that run's semantics trees, so stale trees would put its clicks and hovers
 * on the wrong controls. A run with a fixture filter leaves the other fixtures' trees as an older
 * run wrote them.
 */
fun requireCurrentHeadlessRun(jewelOut: File, scenarioRoot: File, fixtures: List<String> = FIXTURES.map { it.name }) {
    val f = File(jewelOut, "provenance.json")
    require(f.isFile) { "$f is missing: run the headless oracle (gradlew run) before the on-screen oracle" }
    val rec = Json.parseToJsonElement(f.readText()).jsonObject
    val stored = rec["inputs_sha256"]?.jsonPrimitive?.contentOrNull
    require(stored == combinedHash(oracleInputs(repoRoot(), scenarioRoot))) {
        "the headless outputs in $jewelOut are stale: the oracle sources or scenarios changed since that run. " +
            "Run the headless oracle (gradlew run) again before the on-screen oracle"
    }
    val written = (rec["fixtures"] as? JsonArray).orEmpty().mapNotNull { it.jsonPrimitive.contentOrNull }.toSet()
    val missing = fixtures.filter { it !in written }
    require(missing.isEmpty()) {
        "the headless run recorded in $f did not write the fixtures $missing, so their semantics trees may be stale. " +
            "Run the headless oracle (gradlew run) without a fixture filter before the on-screen oracle"
    }
}

/**
 * The `consumed` entries of a record in [out]: each file's path relative to the parent of [out]
 * (where tools/provenance.py resolves it; it may start with `..`), with its sha256.
 */
fun consumedFiles(out: File, files: List<File>): Map<String, String> {
    val parent = out.absoluteFile.normalize().parentFile
    return files.associate { f ->
        val file = f.absoluteFile.normalize()
        file.relativeTo(parent).invariantSeparatorsPath to sha256(file.readBytes())
    }
}
