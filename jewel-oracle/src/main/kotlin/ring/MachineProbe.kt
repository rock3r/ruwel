// Machine probe: the facts about this machine that decide the on-screen goldens, read without
// opening a window. tools/golden_cache.py puts them in each fixture's cache key, so a cached golden
// is never used on another OS version, display scale, screen colour profile, render API or system
// scrollbar settings. The facts are read as the on-screen oracle's provenance record reads them
// (Provenance.kt, OnScreenOracle.kt): the same `os` record, the scale of AWT's default screen, the
// sha256 of that screen's ICC profile without its creation date, the render API that Skiko picks, and the same `scrollbars`
// record (the scroller style and the scroll bar click setting, read through Jewel's own helper). After a capture, golden_cache.py
// checks that the record of the capture agrees, and does not store the goldens if it does not.
// Usage: machineProbe <out.json>
package ring

import java.io.File
import kotlinx.serialization.json.*

fun machineFacts(): JsonObject {
    val config = java.awt.GraphicsEnvironment.getLocalGraphicsEnvironment().defaultScreenDevice.defaultConfiguration
    return buildJsonObject {
        put("os", oracle.osRecord())
        putJsonObject("display") {
            put("scale", config.defaultTransform.scaleX)
            put("icc_sha256", oracle.iccSha256(ScreenCapture.primaryScreenIcc()))
        }
        putJsonObject("renderer") { put("api", org.jetbrains.skiko.SkikoProperties.renderApi.toString()) }
        put("scrollbars", oracle.scrollbarsRecord())
    }
}

fun main(args: Array<String>) {
    val facts = machineFacts()
    File(args[0]).apply { parentFile?.mkdirs() }.writeText(Json { prettyPrint = true }.encodeToString(JsonObject.serializer(), facts) + "\n")
    println("machine: $facts")
    kotlin.system.exitProcess(0)
}
