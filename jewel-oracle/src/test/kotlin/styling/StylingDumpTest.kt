package styling

import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlin.test.fail
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.floatOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

class StylingDumpTest {
    private val docs: Map<StylingVariant, JsonObject> by lazy {
        val dir = Files.createTempDirectory("styling").toFile()
        val files = writeStylingFiles(dir)
        assertEquals(StylingVariant.entries.map { it.fileName }, files.map { it.name })
        StylingVariant.entries.associateWith { Json.parseToJsonElement(dir.resolve(it.fileName).readText()).jsonObject }
    }

    private fun values(v: StylingVariant) = docs.getValue(v)["values"]!!.jsonObject

    private fun value(v: StylingVariant, key: String): JsonElement =
        values(v)[key] ?: fail("${v.fileName} has no value for '$key'")

    // Keys that must be in every file. One or more per root, so a whole section can't go missing.
    private val requiredKeys = listOf(
        "theme.name", "theme.isDark", "contentColor",
        "globalColors.borders.normal", "globalColors.borders.focused", "globalColors.borders.disabled",
        "globalColors.outlines.focused", "globalColors.outlines.error", "globalColors.outlines.warning",
        "globalColors.text.normal", "globalColors.text.disabled", "globalColors.text.info",
        "globalColors.panelBackground", "globalColors.toolwindowBackground",
        "globalMetrics.outlineWidth", "globalMetrics.rowHeight",
        "disabledAppearanceValues.brightness", "disabledAppearanceValues.contrast", "disabledAppearanceValues.alpha",
        "defaultTextStyle.fontFamily", "defaultTextStyle.fontSize", "defaultTextStyle.lineHeight",
        "editorTextStyle.fontFamily", "consoleTextStyle.fontSize",
        "typography.labelTextSize", "typography.h0TextStyle.fontSize", "typography.h4TextStyle.lineHeight",
        "typography.small.fontSize", "typography.medium.fontSize", "typography.regular.fontFamily",
        "button.default.colors.background", "button.default.colors.borderFocused", "button.default.colors.content",
        "button.default.metrics.cornerSize", "button.default.metrics.padding.start", "button.default.metrics.minSize.width",
        "button.default.metrics.focusOutlineExpand", "button.default.focusOutlineAlignment",
        "button.outlined.colors.background", "button.outlined.metrics.borderWidth",
        "checkbox.colors.content", "checkbox.metrics.checkboxSize.width", "checkbox.icons.checkbox.path",
        "radioButton.colors.content", "radioButton.metrics.radioButtonSize.width", "radioButton.icons.radioButton.path",
        "link.colors.content", "link.colors.contentVisited", "link.underlineBehavior",
        "textField.colors.background", "textField.colors.caret", "textField.colors.placeholder",
        "textField.metrics.cornerSize", "textField.metrics.contentPadding.start", "textField.metrics.minSize.height",
        "decoratedWindow.colors.border", "decoratedWindow.metrics.borderWidth",
        "titleBar.colors.background", "titleBar.colors.content", "titleBar.metrics.height",
        "titleBar.icons.closeButton.path",
        // The tooltip's placement is read from FixedCursorPoint's private properties (#280): a name
        // Jewel changes leaves a key out here, and an unsupported entry in nothingIsUnsupported.
        "tooltip.metrics.placement.offset.x", "tooltip.metrics.placement.offset.y",
        "tooltip.metrics.placement.alignment.horizontalBias", "tooltip.metrics.placement.alignment.verticalBias",
        "tooltip.metrics.placement.windowMargin", "tooltip.metrics.showDelay", "tooltip.metrics.regularDisappearDelay",
        "tooltip.autoHideBehavior", "tooltip.colors.background",
    )

    @Test
    fun everyFileHasEveryRequiredKey() {
        for (v in StylingVariant.entries) for (key in requiredKeys) value(v, key)
    }

    @Test
    fun allVariantsHaveTheSameKeys() {
        val light = values(StylingVariant.Light).keys
        for (v in StylingVariant.entries) assertEquals(light, values(v).keys, "keys differ in ${v.fileName}")
    }

    @Test
    fun nothingIsUnsupported() {
        for (v in StylingVariant.entries) {
            val unsupported = docs.getValue(v)["unsupported"]!!.jsonArray
            assertTrue(unsupported.isEmpty(), "${v.fileName} could not serialise: $unsupported")
        }
    }

    @Test
    fun everyValueParses() {
        val color = Regex("^#[0-9A-F]{8}$")
        for (v in StylingVariant.entries) {
            for ((key, value) in values(v)) {
                val ok = when (value) {
                    is JsonNull -> true
                    is JsonPrimitive -> when {
                        value.isString && value.content.startsWith("#") -> color.matches(value.content)
                        value.isString -> value.content.isNotEmpty()
                        else -> value.booleanOrNull != null || value.floatOrNull?.isFinite() == true
                    }
                    is JsonObject -> isKnownObject(value, color)
                    is JsonArray -> false
                }
                assertTrue(ok, "${v.fileName}: '$key' has an unparseable value: $value")
                if (key.contains(".colors.") || key.startsWith("globalColors.")) {
                    val isColor = (value as? JsonPrimitive)?.content?.let { color.matches(it) || it == "unspecified" }
                    assertTrue(isColor == true || value is JsonObject, "${v.fileName}: '$key' is not a colour: $value")
                }
            }
        }
    }

    private fun isKnownObject(o: JsonObject, color: Regex): Boolean = when {
        o.keys == setOf("percent") || o.keys == setOf("em") -> o.values.single().jsonPrimitive.floatOrNull != null
        o["type"]?.jsonPrimitive?.content == "linearGradient" ->
            o["colors"]!!.jsonArray.all { color.matches(it.jsonPrimitive.content) }
        else -> false
    }

    // Known values, checked against Jewel 0.42 sources (int-ui-standalone and ui).
    @Test
    fun knownValuesMatchJewelSources() {
        val light = StylingVariant.Light
        val dark = StylingVariant.Dark
        fun str(v: StylingVariant, key: String) = value(v, key).jsonPrimitive.content
        fun num(v: StylingVariant, key: String) = value(v, key).jsonPrimitive.floatOrNull

        // IntUiDefaultButtonColorFactory.light: background = blue(4) = 0xFF3574F0.
        assertEquals("#3574F0FF", str(light, "button.default.colors.background"))
        // ButtonMetrics.default(): CornerSize(4.dp), padding 12x6, min size 72x28, focus expand 1.5.
        assertEquals(4f, num(light, "button.default.metrics.cornerSize"))
        assertEquals(12f, num(light, "button.default.metrics.padding.start"))
        assertEquals(6f, num(light, "button.default.metrics.padding.top"))
        assertEquals(72f, num(light, "button.default.metrics.minSize.width"))
        assertEquals(28f, num(light, "button.default.metrics.minSize.height"))
        assertEquals(1.5f, num(light, "button.default.metrics.focusOutlineExpand"))
        // ButtonMetrics.outlined(): focusOutlineExpand = Dp.Unspecified.
        assertEquals("unspecified", str(light, "button.outlined.metrics.focusOutlineExpand"))
        // GlobalMetrics.defaults(): outlineWidth 2, rowHeight 24.
        assertEquals(2f, num(light, "globalMetrics.outlineWidth"))
        assertEquals(24f, num(light, "globalMetrics.rowHeight"))
        // DisabledAppearanceValues.light() = (33, -35, 100), dark() = (-70, -70, 100).
        assertEquals(33f, num(light, "disabledAppearanceValues.brightness"))
        assertEquals(-35f, num(light, "disabledAppearanceValues.contrast"))
        assertEquals(-70f, num(dark, "disabledAppearanceValues.brightness"))
        // createDefaultTextStyle(): Inter, 13 sp.
        assertEquals("Inter", str(light, "defaultTextStyle.fontFamily"))
        assertEquals(13f, num(light, "defaultTextStyle.fontSize"))
        assertEquals("JetBrains Mono", str(light, "editorTextStyle.fontFamily"))
        assertEquals("false", str(light, "theme.isDark"))
        assertEquals("true", str(dark, "theme.isDark"))
        // The light-header variant must change the title bar, and only the title bar.
        val header = StylingVariant.LightHeader
        assertTrue(str(light, "titleBar.colors.background") != str(header, "titleBar.colors.background"))
        val diff = values(light).keys.filter { values(light)[it] != values(header)[it] }
        assertTrue(diff.all { it.startsWith("titleBar.") }, "light_header differs outside titleBar: $diff")
    }

    @Test
    fun valuesAreSortedAndStable() {
        for (v in StylingVariant.entries) {
            val keys = values(v).keys.toList()
            assertEquals(keys.sorted(), keys, "${v.fileName} keys are not sorted")
        }
        val again = buildStylingJson(StylingVariant.Light)
        assertEquals(docs.getValue(StylingVariant.Light), again)
    }

    // Ruwel's `cargo test` compares its theme tokens with the copy in parity/jewel_styling/, so that
    // copy must stay equal to what this Jewel version dumps.
    @Test
    fun committedCopyMatchesAFreshDump() {
        val dir = java.io.File("../parity/jewel_styling")
        for (v in StylingVariant.entries) {
            val file = dir.resolve(v.fileName)
            assertTrue(file.isFile, "${file.path} is missing")
            assertEquals(
                docs.getValue(v),
                Json.parseToJsonElement(file.readText()).jsonObject,
                "${file.path} differs from a fresh dump. Update it: ./gradlew dumpStyling -PoutDir=../parity/jewel_styling",
            )
        }
    }

    // The slider's thumb is a CircleShape: four corners of 50 %.
    @Test
    fun aRoundedShapeIsItsFourCorners() {
        val flat = StylingFlattener()
        flat.add("x.shape", androidx.compose.foundation.shape.CircleShape)
        assertEquals(listOf("x.shape.bottomEnd", "x.shape.bottomStart", "x.shape.topEnd", "x.shape.topStart"), flat.values.keys.toList())
        assertEquals(setOf(Json.parseToJsonElement("""{"percent":50.0}""")), flat.values.values.toSet())
        assertTrue(flat.unsupported.isEmpty())
    }

    @Test
    fun unknownTypesAreListedNotDropped() {
        val flat = StylingFlattener()
        flat.add("x.opaque", Thread())
        assertEquals(listOf("x.opaque: java.lang.Thread"), flat.unsupported.toList())
        assertTrue("x.opaque" !in flat.values)
    }
}
