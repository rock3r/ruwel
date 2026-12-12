plugins {
    kotlin("jvm") version "2.3.20"
    application
}

repositories {
    mavenCentral()
    google()
}

dependencies {
    implementation("io.coil-kt.coil3:coil-core:3.2.0")
    runtimeOnly("org.jetbrains.skiko:skiko-awt-runtime-macos-arm64:0.9.4")
}

application { mainClass = "MainKt" }
