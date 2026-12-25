import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.security.MessageDigest
import java.util.Properties

plugins {
    kotlin("jvm") version "2.3.20"
    id("org.jetbrains.kotlin.plugin.compose") version "2.3.20"
    id("org.jetbrains.compose") version "1.13.0"
    application
}

repositories {
    mavenCentral()
    google()
    maven("https://www.jetbrains.com/intellij-repository/releases")
    maven("https://cache-redirector.jetbrains.com/intellij-dependencies")
}

kotlin { jvmToolchain(25) }

// The oracle has no Compose resources of its own. Without this, the Compose plugin generates a
// `Res` class (package jewel_oracle.generated.resources) because components-resources is a
// dependency. That class has no source under src/main, so captureInputs could not hash it, and the
// golden cache keys fell back to every shared input. CaptureSourcesTest checks this.
compose.resources { generateResClass = org.jetbrains.compose.resources.ResourcesExtension.ResourceClassGeneration.Never }

// The Jewel version, from jewel.properties (the only place that names it; docs/PROVENANCE.md). In
// source mode, settings.gradle.kts puts the Jewel build of setup.sh's sources in place of these
// coordinates, and jewelSourceCommit names the commit of those sources.
val jewelProperties = Properties().apply { file("jewel.properties").reader().use { load(it) } }
val jewelVersion: String = jewelProperties.getProperty("jewel.version").trim()
val jewelSourceCommit: String = jewelProperties.getProperty("jewel.source.commit").orEmpty().trim()

// Images the fixtures share with the Rune side, as Jewel loads them from the classpath (Got It's
// GotItImage): assets/<name> is on the oracle's classpath as <name>.
sourceSets["main"].resources.srcDir("../assets")

// Jewel's new-API icon renderer is compiled against coroutines 1.11 (IntelliJ's fork, through
// icons-api), while Compose brings kotlinx-coroutines 1.9. Both land on the classpath, the 1.9
// classes win, and disposing an icon throws NoSuchMethodError (Job.cancel$default). Align
// kotlinx-coroutines with 1.11. The "unaligned" source set below keeps the unaligned classpath on
// purpose, to reproduce that crash (docs/JEWEL_FINDINGS.md).
configurations.matching { !it.name.startsWith("unaligned") }.configureEach {
    resolutionStrategy.eachDependency {
        if (requested.group == "org.jetbrains.kotlinx" && requested.name.startsWith("kotlinx-coroutines-")) useVersion("1.11.0")
    }
    // icons-api also brings IntelliJ's fork of the same library (1.11.0-intellij-1), a jar with the
    // same packages, so both were on the classpath. Each class loaded from whichever jar came first:
    // the shared classes from the plain jar, the fork's own classes from the fork, each built against
    // its own internals. That mix crashed the on-screen oracle at random (#192, ClassCastException:
    // CompletedContinuation cannot be cast to DispatchedContinuation). Nothing on the classpath uses
    // the fork's own classes, so the plain 1.11.0 replaces it. CoroutinesClasspathTest checks it.
    resolutionStrategy.dependencySubstitution {
        substitute(module("org.jetbrains.intellij.deps.kotlinx:kotlinx-coroutines-core-jvm"))
            .using(module("org.jetbrains.kotlinx:kotlinx-coroutines-core-jvm:1.11.0"))
            .because("one coroutines jar on the classpath (#192)")
    }
}

dependencies {
    implementation(compose.desktop.currentOs) { exclude(group = "org.jetbrains.compose.material") }
    implementation("org.jetbrains.jewel:jewel-int-ui-standalone:$jewelVersion")
    // Jewel's Markdown and its Int UI styling, for the markdown fixtures (#422).
    implementation("org.jetbrains.jewel:jewel-markdown-core:$jewelVersion")
    implementation("org.jetbrains.jewel:jewel-markdown-int-ui-standalone-styling:$jewelVersion")
    implementation("org.jetbrains.jewel:jewel-markdown-extensions-autolink:$jewelVersion")
    implementation("org.jetbrains.jewel:jewel-markdown-extensions-front-matter:$jewelVersion")
    implementation("org.jetbrains.jewel:jewel-markdown-extensions-gfm-alerts:$jewelVersion")
    implementation("org.jetbrains.jewel:jewel-markdown-extensions-gfm-tables:$jewelVersion")
    implementation("org.jetbrains.jewel:jewel-markdown-extensions-gfm-strikethrough:$jewelVersion")
    implementation("org.jetbrains.jewel:jewel-markdown-extensions-images:$jewelVersion")
    // The IntelliJ Platform icons JAR (setup.sh fetches it), for the icons fixture.
    implementation(files("../vendor/icons/icons-263.7307.200.jar"))
    @OptIn(org.jetbrains.compose.ExperimentalComposeLibrary::class)
    implementation(compose.uiTest)
    // The navigation dispatcher that Compose's popups take Escape from, for the headless window's
    // back navigation (SceneKeys.kt, #233). Compose brings this version already.
    implementation("org.jetbrains.androidx.navigationevent:navigationevent-compose:1.1.0")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.11.0")
    // For the styling dump: decorated-window styles and reflection over Jewel's style classes.
    implementation("org.jetbrains.jewel:jewel-decorated-window:$jewelVersion")
    implementation(kotlin("reflect"))
    // Compose resources' SVG decoder, for the raster evidence (ring/RasterEvidence.kt). jewel-ui uses
    // it too, but since Jewel 0.43 only as an `implementation` dependency, so it is not on this
    // compile classpath through Jewel.
    implementation(compose.components.resources)
    // Coil's AsyncImage, the oracle of Ruwel's async_image (#634, the async_image fixture).
    implementation("io.coil-kt.coil3:coil-compose:3.2.0")
    testImplementation(kotlin("test"))
}

tasks.test {
    useJUnitPlatform { excludeTags("on-screen") }
    systemProperty("java.awt.headless", "true")
    systemProperty("oracle.repoRoot", rootDir.parentFile.path)
    // Tests read the scenario files, so a changed scenario must rerun them instead of reusing
    // an up-to-date result.
    inputs.dir(rootDir.parentFile.resolve("scenarios")).withPropertyName("scenarios").withPathSensitivity(PathSensitivity.RELATIVE)
    // SpeedSearchDumpTest compares these committed copies with a fresh dump (#221), so a change to
    // them alone must rerun it.
    inputs.file(rootDir.parentFile.resolve("parity/jewel_search/matches.json")).withPropertyName("speedSearchMatches").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.file(rootDir.parentFile.resolve("rune-intui/src/ruwel/search/java_chars.rs")).withPropertyName("javaChars").withPathSensitivity(PathSensitivity.RELATIVE)
    // The same for CodeHighlightingDumpTest (#424), and the samples it reads.
    inputs.dir(rootDir.parentFile.resolve("parity/jewel_code")).withPropertyName("codeTokens").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.file(rootDir.parentFile.resolve("rune-intui/src/ruwel/code/grammars.rs")).withPropertyName("codeGrammars").withPathSensitivity(PathSensitivity.RELATIVE)
}

// Tasks that take the OS focus from the person using the desktop (issue #97) run only with
// -PfocusTests=yes. `./run_parity.sh --focus-tests` warns, asks for confirmation and then passes it.
val focusTestsAllowed = providers.gradleProperty("focusTests").orNull == "yes"
fun Task.requireFocusConsent(what: String) = doFirst {
    if (!focusTestsAllowed) throw GradleException(
        "$what takes the OS focus from whoever uses this desktop, several times. Run it only after that " +
            "person agreed, with -PfocusTests=yes, or through ./run_parity.sh --focus-tests, which asks first.")
}

// Tests that open real windows and bring other apps to the front (tag "on-screen"). They need a
// display, and skip themselves when there is none. ./run_parity.sh --focus-tests runs them before
// the capture.
tasks.register<Test>("onScreenTest") {
    testClassesDirs = sourceSets["test"].output.classesDirs
    classpath = sourceSets["test"].runtimeClasspath
    useJUnitPlatform { includeTags("on-screen") }
    systemProperty("oracle.repoRoot", rootDir.parentFile.path)
    outputs.upToDateWhen { false }
    requireFocusConsent("onScreenTest")
}

application { mainClass.set("oracle.MainKt") }

// The headless oracle opens no window. As an accessory app it cannot activate either, if anything
// in it starts AWT (issue #97).
tasks.named<JavaExec>("run") { systemProperty("apple.awt.UIElement", "true") }

// Provenance.kt hashes the oracle sources and scenarios relative to the repository root.
tasks.withType<JavaExec>().configureEach { systemProperty("oracle.repoRoot", rootDir.parentFile.path) }
// The commit that Jewel was built from, for the provenance records (Provenance.kt). Empty in Maven mode.
tasks.withType<JavaExec>().configureEach { systemProperty("oracle.jewelSourceCommit", jewelSourceCommit) }
tasks.withType<Test>().configureEach { systemProperty("oracle.jewelSourceCommit", jewelSourceCommit) }

// Jewel draws its popups in native windows (#388, NativePopups.kt): JewelFlags.useCustomPopupRenderer
// reads this property when the JVM starts. It is set here, once, for every oracle JVM and every test
// JVM, so both oracles and the tests see the same Jewel. The oracles fail without it.
tasks.withType<JavaExec>().configureEach { systemProperty("jewel.customPopupRender", "true") }
tasks.withType<Test>().configureEach { systemProperty("jewel.customPopupRender", "true") }

tasks.register<JavaExec>("ringProbe") {
    classpath = sourceSets["main"].runtimeClasspath
    mainClass.set("ring.RingProbeKt")
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(25)) })
    args(project.findProperty("out") ?: "out")
}

tasks.register<JavaExec>("ringOnScreen") {
    classpath = sourceSets["main"].runtimeClasspath
    mainClass.set("ring.RingOnScreenKt")
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(25)) })
    args(project.findProperty("out") ?: "out")
    (project.findProperty("renderApi") as String?)?.let { systemProperty("skiko.renderApi", it) }
    // It brings its window to the front and focuses it.
    requireFocusConsent("ringOnScreen")
}

// On-screen evidence for the focus ring and radio glyph entries in docs/JEWEL_FINDINGS.md.
// Usage: ./gradlew rasterEvidence -Pout=<dir> -Pmode=ring|radio [-PrenderApi=SOFTWARE|METAL]
tasks.register<JavaExec>("rasterEvidence") {
    classpath = sourceSets["main"].runtimeClasspath
    mainClass.set("ring.RasterEvidenceKt")
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(25)) })
    args(project.findProperty("out") ?: "out", project.findProperty("mode") ?: "ring")
    // Keeps the patched SVG that Jewel logs at trace level (see ring/CapturingLogManager.kt).
    systemProperty("java.util.logging.manager", "ring.CapturingLogManager")
    (project.findProperty("renderApi") as String?)?.let { systemProperty("skiko.renderApi", it) }
}

// On-screen evidence for the macOS full-screen controls entry. Takes focus and a full-screen Space.
// Usage: ./gradlew fullscreenEvidence -Pout=<dir> -PfocusTests=yes (only with the desktop owner's OK)
tasks.register<JavaExec>("fullscreenEvidence") {
    classpath = sourceSets["main"].runtimeClasspath
    mainClass.set("ring.FullscreenEvidenceKt")
    javaLauncher.set(javaToolchains.launcherFor {
        languageVersion.set(JavaLanguageVersion.of(25))
        vendor.set(JvmVendorSpec.JETBRAINS)
    })
    args(project.findProperty("out") ?: "out", project.findProperty("mode") ?: "edt")
    requireFocusConsent("fullscreenEvidence")
}

tasks.register<JavaExec>("onScreenOracle") {
    classpath = sourceSets["main"].runtimeClasspath
    mainClass.set("ring.OnScreenOracleKt")
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(25)) })
    // ring/ScreenCapture.kt calls CoreGraphics and the Objective-C runtime through the FFM API.
    jvmArgs("--enable-native-access=ALL-UNNAMED")
    // Jewel's JDialogRenderer draws a popup in a window of its own only on the JetBrains Runtime or
    // with Compose's interop blending; on any other JDK it falls back to the in-window popup. The
    // toolchain asks only for Java 25, so the JDK can be any vendor's. The oracle turns blending on
    // always, as Jewel's own on-screen tests and its standalone sample do, so the popups take the same
    // path on every JDK (#388, docs/NATIVE_POPUPS.md). OnScreenOracle.kt fails without it.
    systemProperty("compose.interop.blending", "true")
    // -PoracleFocus=real changes the real OS focus (ring/FocusMode.kt, issue #97). Without it the
    // oracle is an accessory app that takes no focus.
    val focus = project.findProperty("oracleFocus") as String?
    systemProperty("oracle.focus", focus ?: "none")
    if (focus == "real") requireFocusConsent("onScreenOracle -PoracleFocus=real")
    else systemProperty("apple.awt.UIElement", "true")
    // -PoracleInterfere=true: intruder apps come to the front during the run (issue #88). It needs
    // -PoracleFocus=real.
    (project.findProperty("oracleInterfere") as String?)?.takeIf { it.isNotEmpty() }?.let { systemProperty("oracle.interfere", it) }
    // -PoracleTimeoutMinutes=N: the run ends with "bad golden" after N minutes (ring/FailFast.kt, default 15).
    (project.findProperty("oracleTimeoutMinutes") as String?)?.let { systemProperty("oracle.timeoutMinutes", it) }
    // -PoracleOnly=a,b: capture only those fixtures (./run_parity.sh --only).
    (project.findProperty("oracleOnly") as String?)?.takeIf { it.isNotEmpty() }?.let { systemProperty("oracle.only", it) }
    args((project.findProperty("oracleArgs") as String? ?: "").split(" ").filter { it.isNotEmpty() })
}

// The machine facts that the golden cache key holds (ring/MachineProbe.kt). Opens no window.
// Usage: ./gradlew machineProbe -PprobeOut=<file>
tasks.register<JavaExec>("machineProbe") {
    classpath = sourceSets["main"].runtimeClasspath
    mainClass.set("ring.MachineProbeKt")
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(25)) })
    jvmArgs("--enable-native-access=ALL-UNNAMED")
    // An accessory app: no Dock icon, and it never becomes active.
    systemProperty("apple.awt.UIElement", "true")
    args(project.findProperty("probeOut") as String? ?: "../out/machine.json")
}

// Writes styling_light.json, styling_dark.json and styling_light_header.json.
// Usage: ./gradlew dumpStyling -PoutDir=<dir>   (default: ../out/jewel)
tasks.register<JavaExec>("dumpStyling") {
    classpath = sourceSets["main"].runtimeClasspath
    mainClass.set("styling.StylingDumpKt")
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(25)) })
    systemProperty("java.awt.headless", "true")
    args(project.findProperty("outDir") ?: rootProject.file("../out/jewel").path)
}

// Writes Jewel's speed-search matches over a fixed corpus (parity/jewel_search/matches.json) and the
// JVM's character classes the matcher reads (rune-intui/src/ruwel/search/java_chars.rs), for #221.
// Usage: ./gradlew dumpSpeedSearch   (SpeedSearchDumpTest checks the committed copies)
tasks.register<JavaExec>("dumpSpeedSearch") {
    classpath = sourceSets["main"].runtimeClasspath
    mainClass.set("search.SpeedSearchDumpKt")
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(25)) })
    systemProperty("java.awt.headless", "true")
    args(rootProject.file("..").path)
}

// Writes the grammars and colours of Jewel's code highlighter (rune-intui/src/ruwel/code/grammars.rs) and
// the tokens it finds in parity/jewel_code/samples (parity/jewel_code/tokens.json), for #424.
// Usage: ./gradlew dumpCodeHighlighting   (CodeHighlightingDumpTest checks the committed copies)
tasks.register<JavaExec>("dumpCodeHighlighting") {
    classpath = sourceSets["main"].runtimeClasspath
    mainClass.set("code.CodeHighlightingDumpKt")
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(25)) })
    systemProperty("java.awt.headless", "true")
    args(rootProject.file("..").path)
}

// Writes the blocks that Jewel's MarkdownProcessor makes of Markdown with HTML
// (parity/jewel_markdown_html/blocks.json), for #810.
// Usage: ./gradlew dumpMarkdownHtml   (MarkdownHtmlDumpTest checks the committed copy)
tasks.register<JavaExec>("dumpMarkdownHtml") {
    classpath = sourceSets["main"].runtimeClasspath
    mainClass.set("markdown.MarkdownHtmlDumpKt")
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(25)) })
    systemProperty("java.awt.headless", "true")
    args(rootProject.file("..").path)
}

// Jewel's blocks for the sources of its own parser tests, into parity/jewel_markdown_spec/blocks.json (issue #422).
// Usage: ./gradlew dumpMarkdownSpec   (MarkdownSpecDumpTest checks the committed copy)
tasks.register<JavaExec>("dumpMarkdownSpec") {
    classpath = sourceSets["main"].runtimeClasspath
    mainClass.set("markdown.MarkdownSpecDumpKt")
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(25)) })
    systemProperty("java.awt.headless", "true")
    args(rootProject.file("..").path)
}

// The patched icon cells drawn as the IDE's Swing side draws them, through the IntelliJ Platform's
// SVG loader (util-ui, which brings JSVG), for rune-intui/tests/jsvg_patched.rs (issue #56). A
// source set of its own, so util-ui never reaches the oracle's classpath.
// Usage: ./gradlew renderJsvg -PoutDir=<dir>   (default: ../out/jsvg)
val jsvg: SourceSet by sourceSets.creating {
    compileClasspath += sourceSets["main"].compileClasspath
    runtimeClasspath += sourceSets["main"].runtimeClasspath
}
dependencies { "jsvgImplementation"("com.jetbrains.intellij.platform:util-ui:263.9005.84") }

// Reproductions of the entries in docs/JEWEL_FINDINGS.md (#147): headless tests, one class per
// finding, that pass while the finding holds and fail once Jewel or the platform changes. Each
// writes its decisive output to docs/jewel-findings/<number>-<name>.txt. A source set of its own,
// so the IntelliJ Platform's Swing side (icons-impl-intellij, util-ui) and its theme files
// (resources) never reach the oracle's classpath.
// Usage: ./gradlew findingsTest
val findings: SourceSet by sourceSets.creating {
    compileClasspath += sourceSets["main"].output + sourceSets["main"].compileClasspath
    runtimeClasspath += sourceSets["main"].output + sourceSets["main"].runtimeClasspath
}
dependencies {
    "findingsImplementation"(kotlin("test-junit5"))
    "findingsRuntimeOnly"("org.junit.platform:junit-platform-launcher")
    "findingsImplementation"("com.jetbrains.intellij.platform:util-ui:263.9005.84")
    // The Swing frontend of the new icon API (ProxySvgAttributePatcher, AwtColorFilter). Its own
    // dependencies are already on the classpath through Jewel.
    "findingsImplementation"("com.jetbrains.intellij.platform:icons-impl-intellij:263.9005.84") { isTransitive = false }
    // The IDE's theme files (themes/expUI/*.theme.json).
    "findingsImplementation"("com.jetbrains.intellij.platform:resources:263.9005.84") { isTransitive = false }
}

// Jewel built from source brings its own build of the icon API (icons-api, icons-impl). The published
// one, which util-ui and the published POMs name, is another version with the same classes: only one
// of them may be on the classpath.
if (jewelSourceCommit.isNotEmpty()) configurations.matching { it.name.startsWith("findings") }.configureEach {
    for (m in listOf("icons-api", "icons-api-rendering", "icons-impl")) exclude(group = "com.jetbrains.intellij.platform", module = m)
}

// The reproduction of "two coroutines libraries on the classpath": a probe on the classpath a
// standalone Jewel app gets without the alignment above: the oracle's own dependencies, resolved by
// a configuration the alignment skips. ./gradlew findingsTest runs it first. (It extends
// `implementation` rather than repeating the Jewel coordinate.)
val unaligned: SourceSet by sourceSets.creating
configurations["unalignedImplementation"].extendsFrom(configurations["implementation"])
tasks.register<JavaExec>("findingsCoroutines") {
    classpath = unaligned.runtimeClasspath
    mainClass.set("findings.unaligned.CoroutinesProbeKt")
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(25)) })
    systemProperty("java.awt.headless", "true")
    systemProperty("apple.awt.UIElement", "true")
    args(rootDir.parentFile.resolve("docs/jewel-findings").path)
    // The finding is about the published POMs: icons-api on Maven depends on IntelliJ's coroutines
    // fork. Jewel built from source builds icons-api with plain kotlinx-coroutines, so this classpath
    // has one coroutines library and cannot show the finding (docs/JEWEL_FINDINGS.md).
    val fromSource = jewelSourceCommit.isNotEmpty()
    onlyIf("Jewel comes from Maven Central, not from source") { !fromSource }
}

tasks.register<Test>("findingsTest") {
    dependsOn("findingsCoroutines")
    testClassesDirs = findings.output.classesDirs
    classpath = findings.runtimeClasspath
    useJUnitPlatform()
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(25)) })
    systemProperty("java.awt.headless", "true")
    systemProperty("apple.awt.UIElement", "true")
    systemProperty("findings.out", rootDir.parentFile.resolve("docs/jewel-findings").path)
    outputs.upToDateWhen { false }
}

tasks.register<JavaExec>("renderJsvg") {
    classpath = jsvg.runtimeClasspath
    mainClass.set("JsvgRenderKt")
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(25)) })
    systemProperty("java.awt.headless", "true")
    args(project.findProperty("outDir") ?: rootProject.file("../out/jsvg").path)
}

// What the on-screen capture runs, for the golden cache key (tools/golden_cache.py, issue #226).
// Starting from onScreenOracle's main class, it follows the references between the compiled main
// classes (jdeps, from the JDK of onScreenOracle's toolchain), the inline functions they contain
// (Kotlin's SourceDebugExtension), class names in string constants and the names of `const val`
// constants. It maps each class reached to its source file (package and SourceFile attribute) and
// writes, as JSON: each source file reached, with its sha256 and the source files it uses; the
// task's resolved classpath (module coordinates; a content hash for any other file); its JVM
// arguments, system properties and Java launcher; the Kotlin and Compose compiler settings; and the
// sha256 of every file the result was computed from, so a stale result can be found. A path in the
// repository is written relative to it. It hashes sources, not classes: the Compose compiler writes
// other classes for the same source after an incremental build. Opens no window.
// Usage: ./gradlew captureInputs -PcaptureInputsOut=<file>   (default: ../out/capture_inputs.json)
abstract class CaptureInputs : DefaultTask() {
    @get:InputFiles @get:PathSensitive(PathSensitivity.RELATIVE) abstract val classesDirs: ConfigurableFileCollection
    @get:InputFiles @get:PathSensitive(PathSensitivity.RELATIVE) abstract val checkedFiles: ConfigurableFileCollection
    @get:Classpath abstract val taskClasspath: ConfigurableFileCollection
    @get:Internal abstract val artifacts: SetProperty<org.gradle.api.artifacts.result.ResolvedArtifactResult>
    @get:Input abstract val artifactIds: ListProperty<String>
    @get:Input abstract val entries: ListProperty<String>
    @get:Input abstract val taskConfig: Property<String>
    @get:Input abstract val jdeps: Property<String>
    @get:Internal abstract val repoRoot: Property<String>
    @get:OutputFile abstract val outFile: RegularFileProperty
    @get:Inject abstract val exec: ExecOperations

    private fun sha256(bytes: ByteArray) =
        MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }

    /** The SourceFile and SourceDebugExtension attributes of a class file, and its string constants. */
    private fun classAttributes(bytes: ByteArray): Triple<String?, String?, List<String>> {
        val d = DataInputStream(bytes.inputStream())
        d.skipBytes(8)
        val n = d.readUnsignedShort()
        val utf = arrayOfNulls<String>(n)
        val strings = mutableListOf<Int>()
        var i = 1
        while (i < n) {
            when (val tag = d.readUnsignedByte()) {
                1 -> utf[i] = d.readUTF()
                3, 4, 9, 10, 11, 12, 17, 18 -> d.skipBytes(4)
                5, 6 -> { d.skipBytes(8); i++ }
                8 -> strings += d.readUnsignedShort()
                7, 16, 19, 20 -> d.skipBytes(2)
                15 -> d.skipBytes(3)
                else -> throw GradleException("unknown constant pool tag $tag")
            }
            i++
        }
        d.skipBytes(6)
        d.skipBytes(2 * d.readUnsignedShort())
        repeat(2) { repeat(d.readUnsignedShort()) { d.skipBytes(6); repeat(d.readUnsignedShort()) { d.skipBytes(2); d.skipBytes(d.readInt()) } } }
        var source: String? = null
        var smap: String? = null
        repeat(d.readUnsignedShort()) {
            val name = utf[d.readUnsignedShort()]
            val body = ByteArray(d.readInt()).also { d.readFully(it) }
            if (name == "SourceFile") source = utf[((body[0].toInt() and 255) shl 8) or (body[1].toInt() and 255)]
            if (name == "SourceDebugExtension") smap = String(body, Charsets.UTF_8)
        }
        return Triple(source, smap, strings.mapNotNull { utf[it] })
    }

    @TaskAction
    fun write() {
        val root = File(repoRoot.get())
        fun rel(f: File) = f.absoluteFile.relativeTo(root).invariantSeparatorsPath
        // Every source file, by its package and file name.
        val sources = mutableMapOf<Pair<String, String>, File>()
        for (f in checkedFiles.files.filter { it.extension == "kt" || it.extension == "java" }) {
            val pkg = Regex("""^\s*package\s+([\w.]+)""", RegexOption.MULTILINE).find(f.readText())?.groupValues?.get(1) ?: ""
            if (sources.put(pkg to f.name, f) != null) throw GradleException("two source files ${f.name} in package '$pkg'")
        }
        // Every main class: its file, its source file and its inlined source classes.
        val classFile = mutableMapOf<String, File>()
        val sourceFile = mutableMapOf<String, String?>()
        val inlined = mutableMapOf<String, List<String>>()
        val named = mutableMapOf<String, List<String>>()
        val dirs = classesDirs.files.filter { it.isDirectory }
        for (dir in dirs) dir.walkTopDown().filter { it.isFile && it.extension == "class" }.forEach { cf ->
            val name = cf.relativeTo(dir).invariantSeparatorsPath.removeSuffix(".class").replace('/', '.')
            if (name.endsWith("module-info") || name.endsWith("package-info")) return@forEach
            val (source, smap, strings) = classAttributes(cf.readBytes())
            classFile[name] = cf
            sourceFile[name] = source
            // A class started by name, such as a helper process: `ProcessBuilder(java, ..., "ring.FocusHelperKt")`.
            named[name] = strings.map { it.replace('/', '.') }
            // SMAP: "+ <id> <file>" followed by the internal name of the class it belongs to.
            inlined[name] = smap?.substringAfter("*F\n", "")?.substringBefore("*L")?.lines()
                ?.zipWithNext()?.filter { it.first.startsWith("+ ") }?.map { it.second.trim().replace('/', '.') }.orEmpty()
        }
        // A nested class belongs to the file of its top-level class. (Its own SourceFile can name
        // another file: a class copied from an inline function, such as `$$inlined$sortedBy$1`.)
        val fileOf = classFile.keys.associateWith { name ->
            val top = name.substringBefore('$').takeIf { it in classFile } ?: name
            val pkg = top.substringBeforeLast('.', "")
            val src = sourceFile[top] ?: throw GradleException("$top has no SourceFile attribute")
            sources[pkg to src] ?: throw GradleException("no source file $src in package '$pkg' for $name")
        }
        // The references between main classes, from jdeps.
        val out = ByteArrayOutputStream()
        exec.exec {
            commandLine(listOf(jdeps.get(), "-verbose:class", "-filter:none") + dirs.map { it.path })
            standardOutput = out
        }
        val uses = mutableMapOf<String, MutableSet<String>>()
        val line = Regex("""^\s+(\S+)\s+->\s+(\S+)\s""")
        for (l in out.toString().lines()) {
            val m = line.find(l) ?: continue
            val (from, to) = m.destructured
            if (from in classFile && to in classFile) uses.getOrPut(from) { mutableSetOf() } += to
        }
        if (classFile.isNotEmpty() && uses.isEmpty()) throw GradleException("jdeps reported no references between the main classes")
        val classesOf = classFile.keys.groupBy { fileOf.getValue(it) }
        // The compiler copies a `const val` into each class that uses it, with no reference to the
        // class that declares it. So a file also uses every file whose constant names appear in its
        // text. (A name found in a comment only makes the key wider.)
        val constants = classesOf.keys.associateWith { f ->
            Regex("""\bconst\s+val\s+(\w+)""").findAll(f.readText()).map { it.groupValues[1] }.toList()
        }.filterValues { it.isNotEmpty() }
        val fileUses = classesOf.mapValues { (f, cs) ->
            val text = f.readText()
            val byName = constants.filterValues { names -> names.any { Regex("""\b${Regex.escape(it)}\b""").containsMatchIn(text) } }.keys
            (cs.flatMap { c -> uses[c].orEmpty() + (inlined[c].orEmpty() + named[c].orEmpty()).filter { it in classFile } }
                .map { fileOf.getValue(it) } + byName).toSet() - f
        }
        val starts = entries.get().filter { it in classFile }
        if (starts.isEmpty()) throw GradleException("the entry point ${entries.get()} is not a main class")
        val reached = linkedSetOf<File>()
        val todo = ArrayDeque(starts.map { fileOf.getValue(it) })
        while (todo.isNotEmpty()) {
            val f = todo.removeFirst()
            if (reached.add(f)) todo += fileUses[f].orEmpty()
        }
        // The classpath, without the main classes (they are in `sources`).
        val ids = artifacts.get().associate { it.file.absoluteFile to it.id.componentIdentifier }
        val skip = dirs.map { it.absoluteFile }.toSet()
        val classpath = taskClasspath.files.filter { it.exists() && it.absoluteFile !in skip }.map { f: File ->
            val id = ids[f.absoluteFile]
            if (id is org.gradle.api.artifacts.component.ModuleComponentIdentifier) "${id.group}:${id.module}:${id.version} ${f.name}"
            else if (f.isDirectory) "dir ${rel(f)} sha256=" + sha256(f.walkTopDown().filter { it.isFile }.sortedBy { it.path }
                .joinToString("") { "${sha256(it.readBytes())}  ${it.relativeTo(f).invariantSeparatorsPath}\n" }.toByteArray())
            else "file ${f.name} sha256=${sha256(f.readBytes())}"
        }
        val json = groovy.json.JsonOutput.toJson(sortedMapOf(
            "format" to 1,
            "entries" to starts,
            "sources" to reached.associate { f ->
                rel(f) to sortedMapOf(
                    "sha256" to sha256(f.readBytes()),
                    "uses" to fileUses.getValue(f).map(::rel).sorted())
            }.toSortedMap(),
            "classpath" to classpath,
            "task" to groovy.json.JsonSlurper().parseText(taskConfig.get()),
            "checked" to checkedFiles.files.associate { rel(it) to sha256(it.readBytes()) }.toSortedMap(),
        ))
        outFile.get().asFile.apply { parentFile.mkdirs() }.writeText(groovy.json.JsonOutput.prettyPrint(json) + "\n")
    }
}

tasks.register<CaptureInputs>("captureInputs") {
    val oracle = tasks.named<JavaExec>("onScreenOracle").get()
    val repo = rootDir.parentFile
    val main = sourceSets["main"]
    classesDirs.from(main.output.classesDirs)
    dependsOn(main.output)
    // The files the oracle inputs (tools/provenance.py ORACLE_INPUTS) hold, without the scenarios.
    checkedFiles.from(files("build.gradle.kts", "settings.gradle.kts", "jewel.properties", "gradle.properties", "gradle/wrapper/gradle-wrapper.properties"),
        fileTree("src/main") { exclude { it.name.startsWith(".") } },
        fileTree("../assets") { exclude { it.name.startsWith(".") } })
    taskClasspath.from(oracle.classpath)
    val resolved = configurations["runtimeClasspath"].incoming.artifacts.resolvedArtifacts
    artifacts.set(resolved)
    artifactIds.set(resolved.map { set -> set.map { it.id.componentIdentifier.displayName }.sorted() })
    // The main class, and any system property that names a class (such as a log manager).
    entries.set(provider { listOfNotNull(oracle.mainClass.orNull) + oracle.systemProperties.values.map { it.toString() } })
    val launcher = oracle.javaLauncher
    val compile = tasks.named<org.jetbrains.kotlin.gradle.tasks.KotlinCompile>("compileKotlin").get()
    val compose = project.extensions.getByType<org.jetbrains.kotlin.compose.compiler.gradle.ComposeCompilerGradlePluginExtension>()
    val compilerPlugins = configurations["kotlinCompilerPluginClasspathMain"].incoming.artifacts.resolvedArtifacts
    taskConfig.set(provider {
        fun norm(v: Any?) = v?.toString()?.replace(repo.path, "<repo>")
        // How the classes were compiled: the compiler's options, its plugins (such as the Compose
        // compiler) and the Compose compiler's settings.
        val options = compile.compilerOptions
        val compiler = sortedMapOf(
            "jvmTarget" to options.jvmTarget.orNull?.target, "languageVersion" to options.languageVersion.orNull?.version,
            "apiVersion" to options.apiVersion.orNull?.version, "freeCompilerArgs" to options.freeCompilerArgs.get(),
            "optIn" to options.optIn.get(), "javaParameters" to options.javaParameters.orNull,
            "plugins" to compilerPlugins.get().map { it.id.componentIdentifier.displayName }.sorted(),
            "compose" to sortedMapOf(
                "featureFlags" to compose.featureFlags.get().map { it.toString() }.sorted(),
                "includeSourceInformation" to compose.includeSourceInformation.orNull,
                "includeTraceMarkers" to compose.includeTraceMarkers.orNull,
                "stabilityConfigurationFiles" to compose.stabilityConfigurationFiles.get()
                    .map { f -> f.asFile.let { "${norm(it.path)} sha256=" + it.takeIf { it.isFile }?.readBytes()?.let { b -> MessageDigest.getInstance("SHA-256").digest(b).joinToString("") { "%02x".format(it) } } } }),
        )
        groovy.json.JsonOutput.toJson(sortedMapOf(
            "kotlinCompiler" to compiler,
            "mainClass" to oracle.mainClass.orNull,
            "jvmArgs" to oracle.jvmArgs.orEmpty().map(::norm) + oracle.jvmArgumentProviders.flatMap { it.asArguments() }.map(::norm),
            "systemProperties" to oracle.systemProperties.mapValues { norm(it.value) }.toSortedMap(),
            "minHeapSize" to oracle.minHeapSize, "maxHeapSize" to oracle.maxHeapSize,
            "defaultCharacterEncoding" to oracle.defaultCharacterEncoding, "enableAssertions" to oracle.enableAssertions,
            "workingDir" to norm(oracle.workingDir.path),
            "launcher" to launcher.get().metadata.let { mapOf("version" to it.javaRuntimeVersion, "vendor" to it.vendor) },
        ))
    })
    jdeps.set(launcher.map { it.metadata.installationPath.file("bin/jdeps").asFile.path })
    repoRoot.set(repo.path)
    outFile.set(file(project.findProperty("captureInputsOut") as String? ?: "../out/capture_inputs.json"))
}
