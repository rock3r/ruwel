// Finding "New-API icons crash on dispose in a standalone app: two coroutines libraries on the
// classpath". This runs on the classpath Gradle resolves for jewel-int-ui-standalone and Compose for
// Desktop with no version alignment (the "unaligned" source set in build.gradle.kts). It lists the
// coroutines JARs, says which one defines kotlinx.coroutines.Job, then shows one new-API Icon
// headless and disposes it. It exits 0 when the dispose fails as the finding says, 1 otherwise.
// Usage: ./gradlew findingsCoroutines (docs/jewel-findings/08-coroutines.txt).
@file:OptIn(ExperimentalTestApi::class)

package findings.unaligned

import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.runSkikoComposeUiTest
import java.io.File
import kotlin.system.exitProcess
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Icon

fun main(args: Array<String>) {
    val out = mutableListOf(
        "# Finding: new-API icons crash on dispose, two coroutines libraries on the classpath",
        "# Written by jewel-oracle/src/unaligned/kotlin/findings/unaligned/CoroutinesProbe.kt (./gradlew findingsCoroutines).",
        "# Jewel 0.42.0-263.7307.200 and Compose for Desktop 1.12.1, resolved by Gradle with no version alignment.",
        "",
    )
    fun line(s: String = "") { out += s; println(s) }

    line("Coroutines JARs on the classpath, in classpath order:")
    System.getProperty("java.class.path").split(File.pathSeparator).filter { "coroutines" in it }
        .forEach { line("  " + it.substringAfter("files-2.1/").substringBefore("/") + ":" + File(it).name) }
    val job = Class.forName("kotlinx.coroutines.Job")
    line()
    line("kotlinx.coroutines.Job is loaded from: ${job.protectionDomain.codeSource.location.path.substringAfterLast('/')}")
    val cancelDefault = job.declaredMethods.filter { it.name == "cancel\$default" }
    line("Job.cancel\$default in that class: ${if (cancelDefault.isEmpty()) "absent" else cancelDefault.joinToString()}")
    line()
    line("Show one new-API Icon (expui/general/settings.svg from the IntelliJ Platform icons JAR) headless, then dispose the composition:")
    var failure: Throwable? = null
    var drawn = false
    try {
        runSkikoComposeUiTest {
            setContent {
                IntUiTheme(isDark = false) {
                    Icon(contentDescription = null) { image("expui/general/settings.svg", ClassLoader.getSystemClassLoader()) }
                }
            }
            waitForIdle()
            drawn = true
            line("  drawn: yes")
        }
    } catch (t: Throwable) {
        failure = t
    }
    val root = generateSequence(failure) { it.cause }.lastOrNull()
    if (failure == null) {
        line("  disposed without an error.")
    } else {
        line("  dispose failed: ${root}")
        root!!.stackTrace.take(6).forEach { line("    at $it") }
    }
    // The finding exactly: the Icon was drawn, Job has no cancel$default, and disposing it fails with that
    // method missing, thrown from Jewel's icon node.
    val reproduced = drawn && cancelDefault.isEmpty() && root is NoSuchMethodError &&
        root.message == "'void kotlinx.coroutines.Job.cancel\$default(kotlinx.coroutines.Job, java.util.concurrent.CancellationException, int, java.lang.Object)'" &&
        root.stackTrace.firstOrNull()?.let { it.className == "org.jetbrains.jewel.ui.icon.IconRenderNode" && it.methodName == "onDetach" } == true
    line()
    line(
        if (reproduced) "Result: two coroutines libraries are on the classpath, the one without Job.cancel\$default defines Job, and " +
            "disposing the Icon throws NoSuchMethodError from Jewel's icon node. Reproduced."
        else "Result: not reproduced on this classpath."
    )
    File(args.single()).apply { mkdirs() }.resolve("08-coroutines.txt").writeText(out.joinToString("\n", postfix = "\n"))
    exitProcess(if (reproduced) 0 else 1)
}
