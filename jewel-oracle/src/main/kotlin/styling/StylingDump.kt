// Dumps Jewel's Int UI styling values to JSON, so Ruwel can compare its tokens with them.
//
// The values are read inside a real IntUiTheme composition, the same way a Jewel standalone
// app gets them. Nested style classes are walked by reflection, so a new property in Jewel
// shows up in the dump (or in the `unsupported` list) instead of being silently skipped.
//
// Usage: ./gradlew dumpStyling -PoutDir=<dir>   (default: ../out/jewel)
package styling

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.LinearGradient
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.GenericFontFamily
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.TextUnitType
import java.io.File
import kotlin.reflect.KVisibility
import kotlin.reflect.full.memberProperties
import kotlin.reflect.jvm.isAccessible
import androidx.compose.ui.BiasAlignment
import org.jetbrains.jewel.ui.component.FixedCursorPoint
import kotlin.time.Duration
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.jetbrains.jewel.foundation.LocalDisabledAppearanceValues
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.Inter
import org.jetbrains.jewel.intui.standalone.JetBrainsMono
import org.jetbrains.jewel.intui.standalone.styling.macOs
import org.jetbrains.jewel.intui.standalone.styling.tabStrip
import org.jetbrains.jewel.intui.standalone.styling.tabStripMacOs
import org.jetbrains.jewel.intui.standalone.styling.tabStripWindowsAndLinux
import org.jetbrains.jewel.ui.theme.defaultTabStyle
import org.jetbrains.jewel.ui.theme.simpleListItemStyle
import org.jetbrains.jewel.ui.theme.treeStyle
import org.jetbrains.jewel.ui.theme.comboBoxStyle
import org.jetbrains.jewel.ui.theme.popupContainerStyle
import org.jetbrains.jewel.ui.theme.searchMatchStyle
import org.jetbrains.jewel.ui.theme.searchTextFieldStyle
import org.jetbrains.jewel.ui.theme.speedSearchStyle
import org.jetbrains.jewel.ui.theme.editorTabStyle
import org.jetbrains.jewel.intui.standalone.styling.macOsDark
import org.jetbrains.jewel.intui.standalone.styling.macOsLight
import org.jetbrains.jewel.intui.standalone.styling.windowsAndLinux
import org.jetbrains.jewel.intui.standalone.styling.windowsAndLinuxDark
import org.jetbrains.jewel.intui.standalone.styling.windowsAndLinuxLight
import org.jetbrains.jewel.ui.component.styling.ScrollbarColors
import org.jetbrains.jewel.ui.component.styling.ScrollbarMetrics
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility.AlwaysVisible
import org.jetbrains.jewel.ui.component.styling.ScrollbarVisibility.WhenScrolling
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.intui.standalone.theme.darkThemeDefinition
import org.jetbrains.jewel.intui.standalone.theme.default
import org.jetbrains.jewel.intui.standalone.theme.lightThemeDefinition
import org.jetbrains.jewel.intui.window.decoratedWindow
import org.jetbrains.jewel.intui.window.styling.lightWithLightHeader
import org.jetbrains.jewel.ui.ComponentStyling
import org.jetbrains.jewel.ui.icon.IconKey
import org.jetbrains.jewel.ui.theme.badgeStyle
import org.jetbrains.jewel.ui.theme.checkboxStyle
import org.jetbrains.jewel.ui.theme.onOffButtonStyle
import org.jetbrains.jewel.ui.theme.chipStyle
import org.jetbrains.jewel.ui.theme.defaultButtonStyle
import org.jetbrains.jewel.ui.theme.defaultSplitButtonStyle
import org.jetbrains.jewel.ui.theme.iconButtonStyle
import org.jetbrains.jewel.ui.theme.defaultSlimButtonStyle
import org.jetbrains.jewel.ui.theme.defaultBannerStyle
import org.jetbrains.jewel.ui.theme.dividerStyle
import org.jetbrains.jewel.ui.theme.inlineBannerStyle
import org.jetbrains.jewel.ui.theme.circularProgressStyle
import org.jetbrains.jewel.ui.theme.menuStyle
import org.jetbrains.jewel.ui.theme.horizontalProgressBarStyle
import org.jetbrains.jewel.ui.theme.groupHeaderStyle
import org.jetbrains.jewel.ui.theme.linkStyle
import org.jetbrains.jewel.ui.theme.outlinedButtonStyle
import org.jetbrains.jewel.ui.theme.outlinedSplitButtonStyle
import org.jetbrains.jewel.ui.theme.gotItButtonStyle
import org.jetbrains.jewel.ui.theme.gotItTooltipStyle
import org.jetbrains.jewel.ui.theme.tooltipStyle
import org.jetbrains.jewel.ui.theme.outlinedSlimButtonStyle
import org.jetbrains.jewel.ui.theme.radioButtonStyle
import org.jetbrains.jewel.ui.theme.segmentedControlButtonStyle
import org.jetbrains.jewel.ui.theme.segmentedControlStyle
import org.jetbrains.jewel.ui.theme.sliderStyle
import org.jetbrains.jewel.ui.theme.textAreaStyle
import org.jetbrains.jewel.ui.theme.textFieldStyle
import org.jetbrains.jewel.ui.typography
import org.jetbrains.jewel.window.styling.LocalDecoratedWindowStyle
import org.jetbrains.jewel.window.styling.LocalTitleBarStyle
import org.jetbrains.jewel.window.styling.TitleBarStyle

/** The three theme variants the dump covers. */
enum class StylingVariant(val id: String, val isDark: Boolean, val lightHeader: Boolean) {
    Light("light", isDark = false, lightHeader = false),
    Dark("dark", isDark = true, lightHeader = false),
    LightHeader("light_header", isDark = false, lightHeader = true);

    val fileName: String get() = "styling_$id.json"
}

/** Explains how the values in `values` are written. Copied into every file. */
val UNITS: Map<String, String> = mapOf(
    "color" to "#RRGGBBAA hex string (sRGB, alpha last); \"unspecified\" for Color.Unspecified",
    "dp" to "plain number in dp; \"unspecified\" for Dp.Unspecified",
    "sp" to "plain number in sp; em values are written as {\"em\": n}; \"unspecified\" for TextUnit.Unspecified",
    "duration" to "plain number in milliseconds",
    "brush" to "solid brushes as a color string; linear gradients as {\"type\":\"linearGradient\",...}",
    "cornerSize" to "plain number in dp; percent corners as {\"percent\": n}",
    "fontWeight" to "plain number (100..900)",
)

/** Reads the raw style objects from inside an IntUiTheme composition. */
@Composable
private fun ReadRoots(variant: StylingVariant, onRead: (Map<String, Any?>) -> Unit) {
    val theme = if (variant.isDark) JewelTheme.darkThemeDefinition() else JewelTheme.lightThemeDefinition()
    // This is how a standalone app with a decorated window sets up its styling.
    val styling =
        if (variant.lightHeader) {
            ComponentStyling.default().decoratedWindow(titleBarStyle = TitleBarStyle.lightWithLightHeader())
        } else {
            ComponentStyling.default().decoratedWindow()
        }
    IntUiTheme(theme = theme, styling = styling) {
        val t = JewelTheme.typography
        onRead(sortedMapOf(
            "theme.name" to JewelTheme.name,
            "theme.isDark" to JewelTheme.isDark,
            "globalColors" to JewelTheme.globalColors,
            "globalMetrics" to JewelTheme.globalMetrics,
            "disabledAppearanceValues" to LocalDisabledAppearanceValues.current,
            "contentColor" to JewelTheme.contentColor,
            "defaultTextStyle" to JewelTheme.defaultTextStyle,
            "editorTextStyle" to JewelTheme.editorTextStyle,
            "consoleTextStyle" to JewelTheme.consoleTextStyle,
            // Typography getters are @Composable, so they cannot be read by reflection.
            "typography.labelTextStyle" to t.labelTextStyle,
            "typography.labelTextSize" to t.labelTextSize,
            "typography.h0TextStyle" to t.h0TextStyle,
            "typography.h1TextStyle" to t.h1TextStyle,
            "typography.h2TextStyle" to t.h2TextStyle,
            "typography.h3TextStyle" to t.h3TextStyle,
            "typography.h4TextStyle" to t.h4TextStyle,
            "typography.regular" to t.regular,
            "typography.medium" to t.medium,
            "typography.small" to t.small,
            "typography.editorTextStyle" to t.editorTextStyle,
            "typography.consoleTextStyle" to t.consoleTextStyle,
            "button.default" to JewelTheme.defaultButtonStyle,
            "button.outlined" to JewelTheme.outlinedButtonStyle,
            "button.slimDefault" to JewelTheme.defaultSlimButtonStyle,
            "button.slimOutlined" to JewelTheme.outlinedSlimButtonStyle,
            "splitButton.default" to JewelTheme.defaultSplitButtonStyle,
            "splitButton.outlined" to JewelTheme.outlinedSplitButtonStyle,
            "tooltip" to JewelTheme.tooltipStyle,
            "gotItTooltip" to JewelTheme.gotItTooltipStyle,
            "gotItButton" to JewelTheme.gotItButtonStyle,
            "iconButton" to JewelTheme.iconButtonStyle,
            "checkbox" to JewelTheme.checkboxStyle,
            "onOffButton" to JewelTheme.onOffButtonStyle,
            "chip" to JewelTheme.chipStyle,
            "radioButton" to JewelTheme.radioButtonStyle,
            "segmentedControl" to JewelTheme.segmentedControlStyle,
            "segmentedControlButton" to JewelTheme.segmentedControlButtonStyle,
            "slider" to JewelTheme.sliderStyle,
            "link" to JewelTheme.linkStyle,
            "divider" to JewelTheme.dividerStyle,
            "defaultBanner" to JewelTheme.defaultBannerStyle,
            "inlineBanner" to JewelTheme.inlineBannerStyle,
            "horizontalProgressBar" to JewelTheme.horizontalProgressBarStyle,
            "menu" to JewelTheme.menuStyle,
            "circularProgress" to JewelTheme.circularProgressStyle,
            "groupHeader" to JewelTheme.groupHeaderStyle,
            "simpleListItem" to JewelTheme.simpleListItemStyle,
            "lazyTree" to JewelTheme.treeStyle,
            "comboBox" to JewelTheme.comboBoxStyle,
            "popupContainer" to JewelTheme.popupContainerStyle,
            "badge" to JewelTheme.badgeStyle,
            "searchTextField" to JewelTheme.searchTextFieldStyle,
            "speedSearch" to JewelTheme.speedSearchStyle,
            "searchMatch" to JewelTheme.searchMatchStyle,
            // JewelTheme.scrollbarStyle follows the host and its system preferences, so the dump
            // takes each piece on its own, for both platforms.
            "scrollbar.macOs.colors" to if (variant.isDark) ScrollbarColors.macOsDark() else ScrollbarColors.macOsLight(),
            "scrollbar.macOs.metrics" to ScrollbarMetrics.macOs(),
            "scrollbar.windowsAndLinux.colors" to
                if (variant.isDark) ScrollbarColors.windowsAndLinuxDark() else ScrollbarColors.windowsAndLinuxLight(),
            "scrollbar.windowsAndLinux.metrics" to ScrollbarMetrics.windowsAndLinux(),
            "scrollbar.alwaysVisible.macOs" to AlwaysVisible.macOs(),
            "scrollbar.alwaysVisible.windowsAndLinux" to AlwaysVisible.windowsAndLinux(),
            "scrollbar.whenScrolling.macOs" to WhenScrolling.macOs(),
            "scrollbar.whenScrolling.windowsAndLinux" to WhenScrolling.windowsAndLinux(),
            "scrollbar.tabStrip.macOs" to ScrollbarMetrics.tabStripMacOs(),
            "scrollbar.tabStrip.windowsAndLinux" to ScrollbarMetrics.tabStripWindowsAndLinux(),
            "scrollbar.tabStrip.alwaysVisible" to AlwaysVisible.tabStrip(),
            "scrollbar.tabStrip.whenScrolling" to WhenScrolling.tabStrip(),
            // A tab style's scrollbar style follows the host, so the dump leaves it out.
            "tab.default.colors" to JewelTheme.defaultTabStyle.colors,
            "tab.default.metrics" to JewelTheme.defaultTabStyle.metrics,
            "tab.default.icons" to JewelTheme.defaultTabStyle.icons,
            "tab.default.contentAlpha" to JewelTheme.defaultTabStyle.contentAlpha,
            "tab.editor.colors" to JewelTheme.editorTabStyle.colors,
            "tab.editor.metrics" to JewelTheme.editorTabStyle.metrics,
            "tab.editor.icons" to JewelTheme.editorTabStyle.icons,
            "tab.editor.contentAlpha" to JewelTheme.editorTabStyle.contentAlpha,
            "textField" to JewelTheme.textFieldStyle,
            "textArea" to JewelTheme.textAreaStyle,
            "decoratedWindow" to LocalDecoratedWindowStyle.current,
            "titleBar" to LocalTitleBarStyle.current,
        ))
    }
}

/** Runs a headless composition and returns the raw style objects for [variant]. */
@OptIn(ExperimentalTestApi::class)
fun captureRoots(variant: StylingVariant): Map<String, Any?> {
    var roots: Map<String, Any?> = emptyMap()
    runSkikoComposeUiTest(size = Size(10f, 10f), density = Density(1f)) {
        setContent { ReadRoots(variant) { roots = it } }
        waitForIdle()
    }
    check(roots.isNotEmpty()) { "The composition did not run for $variant" }
    return roots
}

/** Turns style objects into a flat, sorted map of property path to JSON value. */
class StylingFlattener {
    val values = sortedMapOf<String, JsonElement>()
    val unsupported = sortedSetOf<String>()

    fun add(path: String, value: Any?, depth: Int = 0) {
        check(depth < 16) { "Too deep at $path" }
        when (value) {
            null -> values[path] = JsonNull
            is Boolean -> values[path] = JsonPrimitive(value)
            is Number -> values[path] = JsonPrimitive(value)
            is String -> values[path] = JsonPrimitive(value)
            is Enum<*> -> values[path] = JsonPrimitive(value.name)
            is Color -> values[path] = color(value)
            is Dp -> values[path] = dp(value)
            is TextUnit -> values[path] = textUnit(value)
            is Duration -> values[path] = JsonPrimitive(value.inWholeMilliseconds)
            is DpSize -> {
                add("$path.width", value.width, depth + 1)
                add("$path.height", value.height, depth + 1)
            }
            is DpOffset -> {
                add("$path.x", value.x, depth + 1)
                add("$path.y", value.y, depth + 1)
            }
            is PaddingValues -> {
                add("$path.start", value.calculateLeftPadding(LayoutDirection.Ltr), depth + 1)
                add("$path.top", value.calculateTopPadding(), depth + 1)
                add("$path.end", value.calculateRightPadding(LayoutDirection.Ltr), depth + 1)
                add("$path.bottom", value.calculateBottomPadding(), depth + 1)
            }
            is CornerSize -> cornerSize(path, value)
            // A rounded shape, such as the slider's CircleShape: its four corners, start and end as in
            // a left-to-right layout.
            is RoundedCornerShape -> {
                cornerSize("$path.topStart", value.topStart)
                cornerSize("$path.topEnd", value.topEnd)
                cornerSize("$path.bottomEnd", value.bottomEnd)
                cornerSize("$path.bottomStart", value.bottomStart)
            }
            is Brush -> brush(path, value)
            is FontFamily -> fontFamily(path, value)
            is TextStyle -> textStyle(path, value, depth)
            is IconKey -> {
                values["$path.path"] = JsonPrimitive(value.path(isNewUi = false))
                values["$path.newUiPath"] = JsonPrimitive(value.path(isNewUi = true))
            }
            // The tooltip's placement keeps its offset, alignment and window margin private.
            is FixedCursorPoint -> privateProperties(path, value, listOf("offset", "alignment", "windowMargin"), depth)
            // An alignment, such as a placement's, by its biases.
            is BiasAlignment -> {
                values["$path.horizontalBias"] = JsonPrimitive(value.horizontalBias)
                values["$path.verticalBias"] = JsonPrimitive(value.verticalBias)
            }
            else -> {
                val name = value::class.qualifiedName ?: value.javaClass.name
                if (name.startsWith("org.jetbrains.jewel.")) reflect(path, value, depth) else unsupported(path, value)
            }
        }
    }

    /** The private properties [names] of [value], read by reflection, each under its name. */
    private fun privateProperties(path: String, value: Any, names: List<String>, depth: Int) {
        val props = value::class.memberProperties.associateBy { it.name }
        for (name in names) {
            val prop = props[name] ?: run { unsupported += "$path.$name: no such property"; null } ?: continue
            prop.isAccessible = true
            add("$path.$name", prop.getter.call(value), depth + 1)
        }
    }

    private fun unsupported(path: String, value: Any) {
        unsupported += "$path: ${value::class.qualifiedName ?: value.javaClass.name}"
    }

    /** Walks every public property of a Jewel class. */
    private fun reflect(path: String, value: Any, depth: Int) {
        val props = value::class.memberProperties.filter { it.visibility == KVisibility.PUBLIC }
        if (props.isEmpty()) {
            unsupported(path, value)
            return
        }
        for (prop in props.sortedBy { it.name }) {
            val v = try {
                prop.getter.call(value)
            } catch (e: Exception) {
                unsupported += "$path.${prop.name}: cannot read (${e.javaClass.simpleName})"
                continue
            }
            add("$path.${prop.name}", v, depth + 1)
        }
    }

    private fun textStyle(path: String, s: TextStyle, depth: Int) {
        add("$path.color", s.color, depth + 1)
        add("$path.background", s.background, depth + 1)
        add("$path.fontFamily", s.fontFamily, depth + 1)
        add("$path.fontSize", s.fontSize, depth + 1)
        add("$path.fontWeight", s.fontWeight?.weight, depth + 1)
        add("$path.fontStyle", s.fontStyle?.toString(), depth + 1)
        add("$path.letterSpacing", s.letterSpacing, depth + 1)
        add("$path.lineHeight", s.lineHeight, depth + 1)
        add("$path.lineHeightStyle", s.lineHeightStyle?.toString(), depth + 1)
        add("$path.textDecoration", s.textDecoration?.toString(), depth + 1)
    }

    private fun fontFamily(path: String, f: FontFamily) {
        val name = when {
            f === FontFamily.Inter -> "Inter"
            f === FontFamily.JetBrainsMono -> "JetBrains Mono"
            f is GenericFontFamily -> f.name
            else -> null
        }
        if (name != null) values[path] = JsonPrimitive(name) else unsupported(path, f)
    }

    private fun cornerSize(path: String, c: CornerSize) {
        // Compose's CornerSize classes are private, but their toString is stable:
        // "CornerSize(size = 4.0.dp)", "CornerSize(size = 50.0%)", "CornerSize(size = 4.0.px)".
        val m = Regex("""CornerSize\(size = (-?[0-9.]+)(\.dp|%|\.px)\)""").matchEntire(c.toString())
        when (m?.groupValues?.get(2)) {
            ".dp" -> values[path] = JsonPrimitive(m.groupValues[1].toFloat())
            "%" -> values[path] = JsonObject(mapOf("percent" to JsonPrimitive(m.groupValues[1].toFloat())))
            else -> {
                // ZeroCornerSize and anything else: measure it at density 1 on a large shape.
                val px = c.toPx(Size(10_000f, 10_000f), Density(1f))
                if (c.toString().contains("Zero")) values[path] = JsonPrimitive(px) else unsupported(path, c)
            }
        }
    }

    private fun brush(path: String, b: Brush) {
        when (b) {
            is SolidColor -> values[path] = color(b.value)
            is LinearGradient -> values[path] = linearGradient(b)
            else -> unsupported(path, b)
        }
    }

    private fun linearGradient(b: LinearGradient): JsonElement {
        fun field(name: String): Any? =
            LinearGradient::class.java.getDeclaredField(name).apply { isAccessible = true }.get(b)
        fun offset(packed: Long): JsonElement {
            val x = Float.fromBits((packed ushr 32).toInt())
            val y = Float.fromBits(packed.toInt())
            fun num(f: Float) = if (f.isFinite()) JsonPrimitive(f) else JsonPrimitive(f.toString())
            return JsonObject(mapOf("x" to num(x), "y" to num(y)))
        }
        @Suppress("UNCHECKED_CAST")
        val colors = (field("colors") as List<Color>).map { color(it) }
        @Suppress("UNCHECKED_CAST")
        val stops = (field("stops") as List<Float>?)?.map { JsonPrimitive(it) }
        return JsonObject(
            sortedMapOf(
                "type" to JsonPrimitive("linearGradient"),
                "colors" to JsonArray(colors),
                "stops" to (stops?.let { JsonArray(it) } ?: JsonNull),
                "start" to offset(field("start") as Long),
                "end" to offset(field("end") as Long),
                "tileMode" to JsonPrimitive(field("tileMode").toString()),
            )
        )
    }

    companion object {
        fun color(c: Color): JsonElement {
            if (c == Color.Unspecified) return JsonPrimitive("unspecified")
            val argb = c.toArgbCompat()
            val rgba = (argb shl 8) or (argb ushr 24)
            return JsonPrimitive("#%08X".format(rgba))
        }

        private fun Color.toArgbCompat(): Int {
            val c = convert(androidx.compose.ui.graphics.colorspace.ColorSpaces.Srgb)
            fun ch(f: Float) = (f * 255f + 0.5f).toInt().coerceIn(0, 255)
            return (ch(c.alpha) shl 24) or (ch(c.red) shl 16) or (ch(c.green) shl 8) or ch(c.blue)
        }

        fun dp(d: Dp): JsonElement = if (d == Dp.Unspecified) JsonPrimitive("unspecified") else JsonPrimitive(d.value)

        fun textUnit(t: TextUnit): JsonElement = when (t.type) {
            TextUnitType.Sp -> JsonPrimitive(t.value)
            TextUnitType.Em -> JsonObject(mapOf("em" to JsonPrimitive(t.value)))
            else -> JsonPrimitive("unspecified")
        }
    }
}

/** Builds the full JSON document for one variant. */
fun buildStylingJson(variant: StylingVariant, roots: Map<String, Any?> = captureRoots(variant)): JsonObject {
    val flat = StylingFlattener()
    for ((path, value) in roots) flat.add(path, value)
    return JsonObject(
        sortedMapOf(
            "jewelVersion" to JsonPrimitive(jewelVersion()),
            // The intellij-community commit Jewel was built from; null when it came from Maven Central.
            "jewelSourceCommit" to JsonPrimitive(oracle.jewelSourceCommit()),
            "theme" to JsonPrimitive(variant.id),
            "units" to JsonObject(UNITS.toSortedMap().mapValues { JsonPrimitive(it.value) }),
            "values" to JsonObject(flat.values),
            "unsupported" to JsonArray(flat.unsupported.map { JsonPrimitive(it) }),
        )
    )
}

/**
 * The Jewel version, read from the name of the jar that holds JewelTheme: `jewel-foundation-<version>.jar`
 * from Maven Central, or `foundation-<version>.jar` when Jewel is built from source.
 */
fun jewelVersion(): String {
    val location = JewelTheme::class.java.protectionDomain?.codeSource?.location?.path ?: return "unknown"
    return Regex("""(?:^|/)(?:jewel-)?foundation-(\d[^/]*)\.jar$""").find(location)?.groupValues?.get(1) ?: "unknown"
}

private val prettyJson = Json { prettyPrint = true }

fun writeStylingFiles(outDir: File): List<File> {
    outDir.mkdirs()
    return StylingVariant.entries.map { variant ->
        val file = File(outDir, variant.fileName)
        file.writeText(prettyJson.encodeToString(JsonElement.serializer(), buildStylingJson(variant)) + "\n")
        file
    }
}

/** The provenance record of the styling dump, next to the headless oracle's own in the same directory. */
const val STYLING_PROVENANCE = "styling.provenance.json"

fun main(args: Array<String>) {
    val outDir = File(args.firstOrNull() ?: "out/jewel")
    // Written last, so a dump that fails part way leaves no record and --skip-jewel refuses to reuse it.
    File(outDir, STYLING_PROVENANCE).delete()
    val files = writeStylingFiles(outDir)
    for (file in files) println("wrote ${file.path}")
    oracle.writeProvenance(outDir, File(oracle.repoRoot(), "scenarios"), "styling", null, "no pixels: values only", emptyList(),
        buildJsonObject { put("api", "none: values only") }, outputs = files, fileName = STYLING_PROVENANCE)
}
