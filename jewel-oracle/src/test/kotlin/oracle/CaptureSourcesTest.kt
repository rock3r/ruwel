package oracle

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * `./gradlew captureInputs` hashes the source file of every main class the on-screen oracle can
 * load, and fails when a class has no source under src/main (#472: the Compose plugin's generated
 * `Res` class). So every package of the main classes must be declared by a source under src/main.
 */
class CaptureSourcesTest {
    @Test
    fun everyMainClassPackageHasASourceUnderSrcMain() {
        val classes = File(Class.forName("oracle.MainKt").protectionDomain.codeSource.location.toURI())
        val sources = File(repoRoot(), "jewel-oracle/src/main")
        val declared = sources.walkTopDown().filter { it.extension == "kt" || it.extension == "java" }
            .map { Regex("""^\s*package\s+([\w.]+)""", RegexOption.MULTILINE).find(it.readText())?.groupValues?.get(1) ?: "" }
            .toSet()
        val packages = classes.walkTopDown().filter { it.isFile && it.extension == "class" }
            .map { it.parentFile.relativeTo(classes).invariantSeparatorsPath.replace('/', '.') }
            .toSortedSet()
        assertEquals(emptyList(), packages.filter { it !in declared }, "packages of $classes with no source under $sources")
    }
}
