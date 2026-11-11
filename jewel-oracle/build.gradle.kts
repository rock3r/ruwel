plugins {
    kotlin("jvm") version "2.3.20"
    id("org.jetbrains.kotlin.plugin.compose") version "2.3.20"
    id("org.jetbrains.compose") version "1.12.1"
    application
}

repositories {
    mavenCentral()
    google()
    maven("https://www.jetbrains.com/intellij-repository/releases")
    maven("https://cache-redirector.jetbrains.com/intellij-dependencies")
}

kotlin { jvmToolchain(25) }

// Jewel's new-API icon renderer is compiled against coroutines 1.11 (IntelliJ's fork, through
// icons-api), while Compose brings kotlinx-coroutines 1.9. Both land on the classpath, the 1.9
// classes win, and disposing an icon throws NoSuchMethodError (Job.cancel$default). Align
// kotlinx-coroutines with 1.11. The "unaligned" source set below keeps the unaligned classpath on
// purpose, to reproduce that crash (docs/JEWEL_FINDINGS.md).
configurations.matching { !it.name.startsWith("unaligned") }.configureEach {
    resolutionStrategy.eachDependency {
        if (requested.group == "org.jetbrains.kotlinx" && requested.name.startsWith("kotlinx-coroutines-")) useVersion("1.11.0")
    }
}

dependencies {
    implementation(compose.desktop.currentOs) { exclude(group = "org.jetbrains.compose.material") }
    implementation("org.jetbrains.jewel:jewel-int-ui-standalone:0.42.0-263.7307.200")
    // The IntelliJ Platform icons JAR (setup.sh fetches it), for the icons fixture.
    implementation(files("../vendor/icons/icons-263.7307.200.jar"))
    @OptIn(org.jetbrains.compose.ExperimentalComposeLibrary::class)
    implementation(compose.uiTest)
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.11.0")
    // For the styling dump: decorated-window styles and reflection over Jewel's style classes.
    implementation("org.jetbrains.jewel:jewel-decorated-window:0.42.0-263.7307.200")
    implementation(kotlin("reflect"))
    testImplementation(kotlin("test"))
}

tasks.test {
    useJUnitPlatform { excludeTags("on-screen") }
    systemProperty("java.awt.headless", "true")
    systemProperty("oracle.repoRoot", rootDir.parentFile.path)
    // Tests read the scenario files, so a changed scenario must rerun them instead of reusing
    // an up-to-date result.
    inputs.dir(rootDir.parentFile.resolve("scenarios")).withPropertyName("scenarios").withPathSensitivity(PathSensitivity.RELATIVE)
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
    args(project.findProperty("out") ?: "out")
    requireFocusConsent("fullscreenEvidence")
}

tasks.register<JavaExec>("onScreenOracle") {
    classpath = sourceSets["main"].runtimeClasspath
    mainClass.set("ring.OnScreenOracleKt")
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(25)) })
    // ring/ScreenCapture.kt calls CoreGraphics and the Objective-C runtime through the FFM API.
    jvmArgs("--enable-native-access=ALL-UNNAMED")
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

// The patched icon cells drawn as the IDE's Swing side draws them, through the IntelliJ Platform's
// SVG loader (util-ui, which brings JSVG), for rune-intui/tests/jsvg_patched.rs (issue #56). A
// source set of its own, so util-ui never reaches the oracle's classpath.
// Usage: ./gradlew renderJsvg -PoutDir=<dir>   (default: ../out/jsvg)
val jsvg: SourceSet by sourceSets.creating {
    compileClasspath += sourceSets["main"].compileClasspath
    runtimeClasspath += sourceSets["main"].runtimeClasspath
}
dependencies { "jsvgImplementation"("com.jetbrains.intellij.platform:util-ui:263.7307.200") }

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
    "findingsImplementation"("com.jetbrains.intellij.platform:util-ui:263.7307.200")
    // The Swing frontend of the new icon API (ProxySvgAttributePatcher, AwtColorFilter). Its own
    // dependencies are already on the classpath through Jewel.
    "findingsImplementation"("com.jetbrains.intellij.platform:icons-impl-intellij:263.7307.200") { isTransitive = false }
    // The IDE's theme files (themes/expUI/*.theme.json).
    "findingsImplementation"("com.jetbrains.intellij.platform:resources:263.7307.200") { isTransitive = false }
}

// The reproduction of "two coroutines libraries on the classpath": a probe on the classpath a
// standalone Jewel app gets without the alignment above: the oracle's own dependencies, resolved by
// a configuration the alignment skips. ./gradlew findingsTest runs it first. (It extends
// `implementation` rather than repeating the Jewel coordinate, which setup.sh reads from this file.)
val unaligned: SourceSet by sourceSets.creating
configurations["unalignedImplementation"].extendsFrom(configurations["implementation"])
tasks.register<JavaExec>("findingsCoroutines") {
    classpath = unaligned.runtimeClasspath
    mainClass.set("findings.unaligned.CoroutinesProbeKt")
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(25)) })
    systemProperty("java.awt.headless", "true")
    systemProperty("apple.awt.UIElement", "true")
    args(rootDir.parentFile.resolve("docs/jewel-findings").path)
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
