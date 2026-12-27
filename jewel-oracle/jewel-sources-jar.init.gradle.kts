// setup.sh builds Jewel from source with this init script. Jewel's Gradle build has no publishing
// tasks, so it makes no sources JARs. This adds a `sourcesJar` task to each Kotlin module. Ruwel
// reads AllIconsKeys.java from the sources JAR of jewel-ui (tools/embed_assets.py).
allprojects {
    plugins.withId("org.jetbrains.kotlin.jvm") {
        extensions.configure<JavaPluginExtension> { withSourcesJar() }
    }
}
