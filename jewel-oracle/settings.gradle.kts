plugins { id("org.gradle.toolchains.foojay-resolver-convention") version "1.0.0" }
rootProject.name = "jewel-oracle"

// Which Jewel the oracle runs on: jewel.properties is the only place that says it (docs/PROVENANCE.md).
// With jewel.source.commit set, the oracle builds Jewel from the sources that setup.sh fetched at that
// commit, as an included build, and Gradle puts those Jewel modules in place of the Maven ones. With
// it empty, build.gradle.kts takes jewel.version from Maven Central.
val jewel = java.util.Properties().apply { file("jewel.properties").reader().use { load(it) } }
val jewelCommit = jewel.getProperty("jewel.source.commit").orEmpty().trim()
if (jewelCommit.isNotEmpty()) {
    val cache = System.getenv("RUWEL_JEWEL_SRC")?.takeIf { it.isNotEmpty() } ?: "${System.getProperty("user.home")}/.cache/ruwel-jewel"
    val jewelDir = file("$cache/$jewelCommit/platform/jewel")
    if (!jewelDir.resolve("settings.gradle.kts").isFile) {
        throw GradleException("Jewel sources at $jewelCommit are not in $jewelDir. Run ./setup.sh first.")
    }
    includeBuild(jewelDir) {
        name = "jewel"
        // The artifact names on Maven Central and the Gradle projects that build them.
        dependencySubstitution {
            for ((artifact, path) in listOf(
                "jewel-foundation" to ":foundation",
                "jewel-ui" to ":ui",
                "jewel-decorated-window" to ":decorated-window",
                "jewel-int-ui-standalone" to ":int-ui:int-ui-standalone",
                "jewel-int-ui-decorated-window" to ":int-ui:int-ui-decorated-window",
                "jewel-markdown-core" to ":markdown:core",
                "jewel-markdown-extensions-autolink" to ":markdown:extensions:autolink",
                "jewel-markdown-extensions-front-matter" to ":markdown:extensions:front-matter",
                "jewel-markdown-extensions-gfm-alerts" to ":markdown:extensions:gfm-alerts",
                "jewel-markdown-extensions-gfm-tables" to ":markdown:extensions:gfm-tables",
                "jewel-markdown-extensions-gfm-strikethrough" to ":markdown:extensions:gfm-strikethrough",
                "jewel-markdown-extensions-images" to ":markdown:extensions:images",
                "jewel-markdown-int-ui-standalone-styling" to ":markdown:int-ui-standalone-styling",
            )) substitute(module("org.jetbrains.jewel:$artifact")).using(project(path))
        }
    }
}
