// The control for "New-API icons crash on dispose in a standalone app: two coroutines libraries on
// the classpath" (its reproduction is src/unaligned/kotlin/findings/unaligned/CoroutinesProbe.kt):
// the same show-and-dispose on the oracle's aligned classpath, which this source set uses.
package findings

import java.io.File
import kotlin.test.Test
import kotlin.test.assertTrue

class Finding08AlignedControlTest {
    @Test
    fun theSameIconDisposesCleanlyOnTheAlignedClasspath() =
        evidence("08-coroutines-aligned.txt", "Control for finding 8: the same Icon on the classpath aligned with coroutines 1.11.0") {
            line("Coroutines JARs on the classpath, in classpath order:")
            System.getProperty("java.class.path").split(File.pathSeparator).filter { "coroutines" in it }
                .forEach { line("  " + it.substringAfter("files-2.1/").substringBefore("/") + ":" + File(it).name) }
            val job = Class.forName("kotlinx.coroutines.Job")
            line()
            line("kotlinx.coroutines.Job is loaded from: ${job.protectionDomain.codeSource.location.path.substringAfterLast('/')}")
            val cancelDefault = job.declaredMethods.any { it.name == "cancel\$default" }
            line("Job.cancel\$default in that class: ${if (cancelDefault) "present" else "absent"}")
            jewelIcon(16) { image("expui/general/settings.svg", loader) }
            line("Show one new-API Icon and dispose it: disposed without an error.")
            assertTrue(cancelDefault)
        }
}
