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

dependencies {
    implementation(compose.desktop.currentOs) { exclude(group = "org.jetbrains.compose.material") }
    implementation("org.jetbrains.jewel:jewel-int-ui-standalone:0.42.0-263.7307.200")
    @OptIn(org.jetbrains.compose.ExperimentalComposeLibrary::class)
    implementation(compose.uiTest)
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.11.0")
}

application { mainClass.set("oracle.MainKt") }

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
}

tasks.register<JavaExec>("onScreenOracle") {
    classpath = sourceSets["main"].runtimeClasspath
    mainClass.set("ring.OnScreenOracleKt")
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(25)) })
    args((project.findProperty("oracleArgs") as String? ?: "").split(" ").filter { it.isNotEmpty() })
}
