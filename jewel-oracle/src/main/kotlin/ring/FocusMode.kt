// How the on-screen oracle treats the OS focus (issue #97). People use the Mac while the parity
// harness runs, so a default run must never take the focus from them.
//
// NONE (the default): the oracle is an accessory app (apple.awt.UIElement), its windows cannot take
// the focus, and it never asks macOS to activate it. The windows stay inactive for the whole run.
// The window activation that a scenario intends reaches Compose through LocalWindowInfo, as in the
// headless oracle (oracle.WindowFocus), so a golden shows the same pixels as with real focus.
// NoFocusGuard checks that the oracle really took no focus.
//
// REAL (./run_parity.sh --focus-tests, and the nightly run): the oracle activates its window before
// every scenario, and a `window` step brings a helper app to the front (WindowFocusDriver).
package ring

import java.lang.foreign.Arena
import java.lang.foreign.FunctionDescriptor
import java.lang.foreign.Linker
import java.lang.foreign.MemorySegment
import java.lang.foreign.SymbolLookup
import java.lang.foreign.ValueLayout.ADDRESS
import java.lang.foreign.ValueLayout.JAVA_BOOLEAN
import java.lang.foreign.ValueLayout.JAVA_INT

enum class FocusMode {
    /** Takes no focus: the window activation is simulated for Compose. */
    NONE,
    /** Changes the real OS focus: needs consent from the person at the desktop. */
    REAL;

    /** Whether the oracle's windows may take the focus. */
    val focusableWindows get() = this == REAL

    companion object {
        /**
         * The mode from the system properties `oracle.focus` ([focus]) and `oracle.interfere`
         * ([interfere]). Interference brings other apps to the front, so it needs [REAL].
         */
        fun of(focus: String?, interfere: String?): FocusMode {
            val mode = when (focus) {
                null, "", "none" -> NONE
                "real" -> REAL
                else -> throw IllegalArgumentException("oracle.focus must be \"none\" or \"real\", not \"$focus\"")
            }
            require(interfere != "true" || mode == REAL) {
                "interference mode (oracle.interfere) brings other apps to the front, so it needs oracle.focus=real " +
                    "(./run_parity.sh --interfere asks for it)"
            }
            return mode
        }

        fun fromSystemProperties() = of(System.getProperty("oracle.focus"), System.getProperty("oracle.interfere"))
    }
}

/** What macOS reports about this app: whether it is active, and whether it is the frontmost app. */
data class AppFocus(val active: Boolean, val frontmost: Boolean)

/**
 * Checks, in [FocusMode.NONE], that the oracle takes no focus. Window listeners report each time a
 * window of the oracle became active or focused ([record]), and [violations] also asks macOS
 * whether this app is active or in front ([appState], null where the platform cannot tell).
 */
class NoFocusGuard(private val appState: () -> AppFocus? = Activation::current) {
    private val events = java.util.Collections.synchronizedList(mutableListOf<String>())
    var checks = 0; private set

    fun record(event: String) { events += event }

    /** Reports to [record] when [window] becomes active or gains the focus. */
    fun watch(window: java.awt.Window, name: String) {
        val l = object : java.awt.event.WindowAdapter() {
            override fun windowActivated(e: java.awt.event.WindowEvent) = record("$name became the active window")
            override fun windowGainedFocus(e: java.awt.event.WindowEvent) = record("$name gained the focus")
        }
        window.addWindowListener(l)
        window.addWindowFocusListener(l)
    }

    /** Everything that shows the oracle took the focus so far. Empty when it took none. */
    fun violations(): List<String> {
        checks++
        val now = appState()
        return synchronized(events) { events.toList() } + listOfNotNull(
            "macOS reports the oracle app as active".takeIf { now?.active == true },
            "the oracle app is the frontmost app".takeIf { now?.frontmost == true },
        )
    }
}

/** Reads this app's activation from AppKit, through the FFM API (as ScreenCapture.kt does). */
object Activation {
    private val linker = Linker.nativeLinker()
    private val objc by lazy { SymbolLookup.libraryLookup("/usr/lib/libobjc.A.dylib", Arena.global()) }
    // Loads AppKit, so that objc_getClass finds NSApplication and NSWorkspace.
    private val appKit by lazy { SymbolLookup.libraryLookup("/System/Library/Frameworks/AppKit.framework/AppKit", Arena.global()) }
    private val getClass by lazy { linker.downcallHandle(objc.find("objc_getClass").orElseThrow(), FunctionDescriptor.of(ADDRESS, ADDRESS)) }
    private val selector by lazy { linker.downcallHandle(objc.find("sel_registerName").orElseThrow(), FunctionDescriptor.of(ADDRESS, ADDRESS)) }
    private val msgSend by lazy { objc.find("objc_msgSend").orElseThrow() }
    private val send by lazy { linker.downcallHandle(msgSend, FunctionDescriptor.of(ADDRESS, ADDRESS, ADDRESS)) }
    private val sendBool by lazy { linker.downcallHandle(msgSend, FunctionDescriptor.of(JAVA_BOOLEAN, ADDRESS, ADDRESS)) }
    private val sendInt by lazy { linker.downcallHandle(msgSend, FunctionDescriptor.of(JAVA_INT, ADDRESS, ADDRESS)) }

    private fun cls(name: String): MemorySegment = Arena.ofConfined().use { getClass.invokeExact(it.allocateFrom(name)) as MemorySegment }
    private fun sel(name: String): MemorySegment = Arena.ofConfined().use { selector.invokeExact(it.allocateFrom(name)) as MemorySegment }

    /** This app's activation on macOS; null on other platforms. */
    fun current(): AppFocus? {
        if (!System.getProperty("os.name").startsWith("Mac")) return null
        appKit
        val app = send.invokeExact(cls("NSApplication"), sel("sharedApplication")) as MemorySegment
        val active = app != MemorySegment.NULL && (sendBool.invokeExact(app, sel("isActive")) as Boolean)
        val workspace = send.invokeExact(cls("NSWorkspace"), sel("sharedWorkspace")) as MemorySegment
        val front = send.invokeExact(workspace, sel("frontmostApplication")) as MemorySegment
        val pid = if (front == MemorySegment.NULL) -1 else sendInt.invokeExact(front, sel("processIdentifier")) as Int
        return AppFocus(active, pid.toLong() == ProcessHandle.current().pid())
    }
}
