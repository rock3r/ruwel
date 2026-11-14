package oracle

import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * #192: exactly one jar on the classpath holds kotlinx.coroutines. IntelliJ's fork of the library
 * (kotlinx-coroutines-core-jvm 1.11.0-intellij-1, through icons-api) has the same packages as the
 * plain jar, with its own build of shared internals. With both on the classpath, a run mixed
 * classes from the two and crashed the on-screen oracle at random (ClassCastException:
 * CompletedContinuation cannot be cast to DispatchedContinuation). build.gradle.kts replaces the
 * fork; the test classpath holds the oracle's runtime classpath, so it sees the same jars.
 *
 * The copies are counted through the test's class loader, not java.class.path: under Gradle's test
 * worker that property can hold only the worker's own jar.
 */
class CoroutinesClasspathTest {
    @Test
    fun oneJarHoldsKotlinxCoroutines() {
        val copies = javaClass.classLoader.getResources("kotlinx/coroutines/Job.class").toList().map { it.toString() }
        assertEquals(1, copies.size, "copies of kotlinx/coroutines/Job.class: $copies")
    }
}
