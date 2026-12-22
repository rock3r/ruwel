// On-screen goldens for clocked fixtures (#247) and timed ones (#282). A clocked fixture's animations
// must be drawn at fixed times (#168, Clock.kt), a timed fixture's steps happen at fixed times, and a
// Compose window's clock can't be paused. So the on-screen oracle runs the fixture as the headless
// oracle does, in a Compose test with its clock paused, on a thread of its own, plays the steps there
// with the headless oracle's ScenarioPlayer, and draws that test's scene on the window's GPU (Metal)
// canvas at each snap. The window's own
// clock keeps running; only the drawing comes from the test. The goldens are the test's compositing
// drawn by the window's Skia GPU backend, not a Compose window of their own, and they are recorded as
// "on_screen_scene" (docs/ADDING_A_COMPONENT.md, "Clocked fixtures").
@file:OptIn(androidx.compose.ui.test.ExperimentalTestApi::class, androidx.compose.ui.InternalComposeUiApi::class)

package ring

import androidx.compose.ui.scene.ComposeScene
import androidx.compose.ui.test.SkikoComposeUiTest
import fixtures.Fixture
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import oracle.SCALE
import oracle.ScenarioPlayer
import oracle.runComposeTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject

/** How long the window waits for the test thread at each hand-off before the run fails. */
const val CLOCKED_HANDOFF_SECONDS = 30L

/** The Compose version on the oracle's classpath, for messages. */
private fun composeVersion(): String = androidx.compose.ui.Modifier::class.java.`package`?.implementationVersion ?: "unknown"

/**
 * The scene a [SkikoComposeUiTest] draws: its private field `scene`. Compose has no public way to
 * reach it; ClockedSceneTest fails at once when a Compose update renames or retypes it.
 */
internal fun sceneOf(test: SkikoComposeUiTest): ComposeScene {
    val field = runCatching { SkikoComposeUiTest::class.java.getDeclaredField("scene") }.getOrNull()
        ?: error("the field scene was not found in SkikoComposeUiTest of Compose ${composeVersion()}; the on-screen capture of clocked fixtures (ClockedScene.kt) needs it")
    field.isAccessible = true
    return field.get(test) as? ComposeScene
        ?: error("the field scene of SkikoComposeUiTest of Compose ${composeVersion()} is not a ComposeScene; the on-screen capture of clocked fixtures (ClockedScene.kt) needs one")
}

/**
 * A clocked or timed [fixture] in a paused Compose test on a thread of its own, at the headless
 * oracle's density ([SCALE]). [start] composes it and draws the first frame, as the headless run
 * does (startClock); [perform] plays a step as the headless run does (ScenarioPlayer), and
 * [advanceMs] plays a clock step. Between calls the test thread waits,
 * so the window can draw [scene] safely. Every hand-off waits at most [timeoutSeconds]; when the
 * test thread fails or doesn't answer, the call throws with the reason.
 */
class ClockedScene(private val fixture: Fixture, private val timeoutSeconds: Long = CLOCKED_HANDOFF_SECONDS) : AutoCloseable {
    private sealed interface Command { data class Step(val step: JsonObject) : Command; data object Close : Command }
    private val commands = LinkedBlockingQueue<Command>()
    private val answers = LinkedBlockingQueue<Result<ComposeScene>>()
    private var thread: Thread? = null

    private var scene: ComposeScene? = null
    /** True from a command to its answer: the test thread may be changing the scene then. */
    private val busy = AtomicBoolean(false)

    /** The density the scene draws at: the window's scale must be the same. */
    val density: Float get() = SCALE

    fun start() {
        check(fixture.pausedClock) { "${fixture.name} is neither clocked nor timed" }
        check(thread == null) { "${fixture.name}: the clocked scene has started already" }
        thread = Thread({
            try {
                runComposeTest(fixture) {
                    fixture.reset()
                    val player = ScenarioPlayer(this, fixture, wholePointPopups = true)
                    player.setContent()
                    player.startClock()
                    waitForIdle()
                    val s = sceneOf(this)
                    answers.put(Result.success(s))
                    while (true) {
                        when (val c = commands.poll(timeoutSeconds, TimeUnit.SECONDS)) {
                            is Command.Step -> {
                                player.perform(c.step)
                                answers.put(Result.success(s))
                            }
                            Command.Close, null -> break
                        }
                    }
                }
            } catch (t: Throwable) {
                answers.put(Result.failure(t))
            }
        }, "clocked-scene-${fixture.name}").apply { isDaemon = true }
        busy.set(true)
        thread!!.start()
        scene = answer("start")
    }

    /**
     * Draws the scene's latest frame on [canvas], one pixel to one, and returns whether it did. It
     * runs on the window's thread while the scene belongs to the test's thread, which is safe only
     * while that thread waits for its next command. The window can redraw at any time, also during
     * a clock step, so it draws nothing while a command is under way (and before [start]); the
     * capture comes only after the answer, so it shows the frame the step asked for.
     */
    fun draw(canvas: androidx.compose.ui.graphics.Canvas): Boolean {
        if (busy.get()) return false
        val s = scene ?: return false
        s.draw(canvas)
        return true
    }

    /**
     * Plays [step] (ScenarioPlayer) and returns once the scene shows it. The steps were checked
     * against the fixture before (Clock.kt checkClockSteps).
     */
    fun perform(step: JsonObject) {
        check(thread != null) { "${fixture.name}: start the clocked scene first" }
        busy.set(true)
        commands.put(Command.Step(step))
        answer("a ${step["op"]} step")
    }

    /** Plays a clock step of [ms] ms. */
    fun advanceMs(ms: Long) = perform(Json.parseToJsonElement("""{"op": "clock", "ms": $ms}""").jsonObject)

    /** The test thread's answer to the command under way. The scene stays busy unless it answers. */
    private fun answer(what: String): ComposeScene {
        val a = answers.poll(timeoutSeconds, TimeUnit.SECONDS)
            ?: error("${fixture.name}: the clocked scene's test thread did not answer $what within $timeoutSeconds s")
        val s = a.getOrElse { throw IllegalStateException("${fixture.name}: the clocked scene's test failed at $what: $it", it) }
        busy.set(false)
        return s
    }

    override fun close() {
        busy.set(true)
        commands.put(Command.Close)
        thread?.join(TimeUnit.SECONDS.toMillis(timeoutSeconds))
    }
}
