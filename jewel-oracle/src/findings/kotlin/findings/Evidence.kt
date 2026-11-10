// Helpers for the reproductions of docs/JEWEL_FINDINGS.md: the decisive output of each one goes to
// docs/jewel-findings/<file>, so a reviewer can read what the run showed without running it.
package findings

import java.io.File

/** Collects the lines a reproduction prints and writes them to docs/jewel-findings/[file]. */
class Evidence(private val file: String, title: String) {
    private val lines = mutableListOf(
        "# $title",
        "# Written by jewel-oracle/src/findings/kotlin/findings/ (./gradlew findingsTest in jewel-oracle/).",
        "# Jewel 0.42.0-263.7307.200, IntelliJ Platform 263.7307.200, Compose ${composeVersion()}.",
        "",
    )

    fun line(text: String = "") {
        lines += text
        println(text)
    }

    fun write() {
        val dir = File(System.getProperty("findings.out") ?: error("findings.out is not set; run ./gradlew findingsTest"))
        dir.mkdirs()
        File(dir, file).writeText(lines.joinToString("\n", postfix = "\n"))
    }
}

/** Runs [block] with an [Evidence] for [file] and writes it, also when [block] throws. */
fun evidence(file: String, title: String, block: Evidence.() -> Unit) {
    val e = Evidence(file, title)
    try {
        e.block()
    } catch (t: Throwable) {
        e.line("FAILED: $t")
        throw t
    } finally {
        e.write()
    }
}

private fun composeVersion(): String =
    androidx.compose.ui.Modifier::class.java.`package`?.implementationVersion ?: "1.12.1"

fun hex(argb: Int) = "#%08X".format(argb)
