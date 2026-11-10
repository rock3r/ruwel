// Findings "Int UI standalone defaults that differ from the IDE theme" and "Dark outlined button
// background differs from the IDE theme". The IDE side is the IntelliJ Platform's own theme files
// (themes/expUI/*.theme.json in com.jetbrains.intellij.platform:resources:263.7307.200), resolved
// with their parent theme and named colours, and passed through the IDE code that reads them: the
// JBUI.CurrentTheme getters in util-ui 263.7307.200, which the Swing components call. The Jewel
// side is read from a live IntUiTheme.
package findings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.unit.dp
import com.intellij.util.ui.JBUI
import javax.swing.UIManager
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.OutlinedButton
import org.jetbrains.jewel.ui.component.Text
import org.jetbrains.jewel.ui.theme.checkboxStyle
import org.jetbrains.jewel.ui.theme.outlinedButtonStyle

class ThemeFindingsTest {
    /** One IDE theme file: its named colours and its flattened `ui` keys, with its parent's under them. */
    private class Theme(file: String) {
        val name: String
        val parent: Theme?
        private val colors = mutableMapOf<String, String>()
        private val ui = mutableMapOf<String, String>()

        init {
            val root = Json.parseToJsonElement(read(file)).jsonObject
            name = root["name"]!!.jsonPrimitive.content
            root["colors"]?.jsonObject?.forEach { (k, v) -> colors[k] = v.jsonPrimitive.content }
            fun flatten(prefix: String, o: JsonObject) {
                for ((k, v) in o) {
                    val key = if (prefix.isEmpty()) k else "$prefix.$k"
                    if (v is JsonObject) flatten(key, v) else if (v is JsonPrimitive) ui[key] = v.content
                }
            }
            root["ui"]?.jsonObject?.let { flatten("", it) }
            parent = when (root["parentTheme"]?.jsonPrimitive?.content) {
                "Darcula" -> Theme("themes/darcula.theme.json")
                else -> null
            }
        }

        /** The raw value of [key] and the file that set it, looking in the parents too. */
        fun raw(key: String): Pair<String, String>? = ui[key]?.let { it to name } ?: parent?.raw(key)

        /** [value] with named colours replaced, as the IDE's theme loader does. */
        fun color(value: String): String = colors[value]?.let { color(it) } ?: parent?.colorOrNull(value) ?: value
        private fun colorOrNull(value: String): String? = colors[value]?.let { color(it) } ?: parent?.colorOrNull(value)

        companion object {
            fun read(file: String) = Theme::class.java.classLoader.getResourceAsStream(file)!!.readAllBytes().decodeToString()
        }
    }

    private fun awt(hex: String): java.awt.Color {
        val h = hex.removePrefix("#")
        val v = h.toLong(16).toInt()
        return if (h.length == 8) java.awt.Color(v ushr 8 or (v shl 24), true) else java.awt.Color(v)
    }

    private fun awtHex(c: java.awt.Color?) = if (c == null) "null" else "#%06X".format(c.rgb and 0xFFFFFF) + if (c.alpha != 255) " alpha ${c.alpha}" else ""
    private fun composeHex(c: Color) = "#%06X".format(c.toArgb() and 0xFFFFFF) + if (c.alpha < 1f) " alpha ${(c.alpha * 255).toInt()}" else ""

    /** Puts the resolved IDE values of [keys] into UIManager, so the JBUI getters read them as in the IDE. */
    private fun install(theme: Theme, keys: List<String>) {
        for (k in keys) UIManager.put(k, null)
        for (k in keys) {
            val (raw, _) = theme.raw(k) ?: continue
            val resolved = theme.color(raw)
            UIManager.put(k, if (resolved.startsWith("#")) awt(resolved) else resolved.toIntOrNull() ?: resolved)
        }
    }

    private data class Jewel(val warning: Color, val focusedError: Color, val error: Color, val borderFocused: Color, val gap: Float, val background: Color)

    private fun jewel(dark: Boolean): Jewel {
        var j: Jewel? = null
        renderCompose(10, 10) {
            IntUiTheme(isDark = dark) {
                val g = JewelTheme.globalColors
                val b = JewelTheme.outlinedButtonStyle.colors
                j = Jewel(g.text.warning, g.outlines.focusedError, g.outlines.error,
                    (b.borderFocused as androidx.compose.ui.graphics.SolidColor).value, JewelTheme.checkboxStyle.metrics.iconContentGap.value,
                    (b.background as androidx.compose.ui.graphics.SolidColor).value)
                // Something to draw: the capture of an empty root fails.
                Box(Modifier.size(10.dp))
            }
        }
        return j!!
    }

    private val keys = listOf("Label.warningForeground", "Component.errorFocusColor", "Component.inactiveErrorFocusColor",
        "Button.focusedBorderColor", "CheckBox.textIconGap", "Button.startBackground", "Button.endBackground")

    @Test
    fun standaloneDefaultsDifferFromTheIdeTheme() =
        evidence("13-standalone-defaults.txt", "Finding: Int UI standalone defaults that differ from the IDE theme") {
            line("IDE: themes/expUI/expUI_light.theme.json (parent IntelliJ, which has no theme file) and expUI_dark.theme.json")
            line("(parent Darcula, themes/darcula.theme.json), from com.jetbrains.intellij.platform:resources:263.7307.200.")
            line("Each IDE value is the key's raw value (and the file that sets it), the named colour resolved, and what the")
            line("IDE code that reads the key returns with it installed in UIManager.")
            line()
            data class Row(val what: String, val ide: String, val jewel: String)
            val rows = mutableListOf<Row>()
            for (dark in listOf(false, true)) {
                val theme = Theme(if (dark) "themes/expUI/expUI_dark.theme.json" else "themes/expUI/expUI_light.theme.json")
                install(theme, keys)
                val j = jewel(dark)
                val mode = if (dark) "dark" else "light"
                fun ide(key: String, getter: String, value: Any?): String {
                    val r = theme.raw(key)
                    val shown = if (value is java.awt.Color?) awtHex(value) else value.toString()
                    return "$key = ${r?.first ?: "unset"}${r?.let { " (${it.second})" } ?: ""}; $getter -> $shown"
                }
                rows += Row("$mode globalColors.text.warning",
                    ide("Label.warningForeground", "JBUI.CurrentTheme.Label.warningForeground()", JBUI.CurrentTheme.Label.warningForeground()), composeHex(j.warning))
                rows += Row("$mode globalColors.outlines.focusedError",
                    ide("Component.errorFocusColor", "JBUI.CurrentTheme.Focus.errorColor(true)", JBUI.CurrentTheme.Focus.errorColor(true)), composeHex(j.focusedError))
                rows += Row("$mode globalColors.outlines.error",
                    ide("Component.inactiveErrorFocusColor", "JBUI.CurrentTheme.Focus.errorColor(false)", JBUI.CurrentTheme.Focus.errorColor(false)), composeHex(j.error))
                rows += Row("$mode button.outlined.colors.borderFocused",
                    ide("Button.focusedBorderColor", "JBUI.CurrentTheme.Button.focusBorderColor(false)", JBUI.CurrentTheme.Button.focusBorderColor(false)), composeHex(j.borderFocused))
                rows += Row("$mode checkbox.metrics.iconContentGap",
                    ide("CheckBox.textIconGap", "UIManager.getInt (DarculaCheckBoxUI.textIconGap reads this key)", UIManager.getInt("CheckBox.textIconGap")), "${j.gap} dp")
            }
            for (r in rows) {
                line(r.what)
                line("  IDE:   ${r.ide}")
                line("  Jewel: ${r.jewel}")
            }
            val differ = rows.filter { r -> !r.ide.endsWith("-> ${r.jewel}") && !(r.jewel.endsWith(" dp") && r.ide.endsWith("-> ${r.jewel.removeSuffix(".0 dp")}")) }
            line()
            line("Rows where the IDE getter and Jewel disagree: ${differ.size}")
            differ.forEach { line("  ${it.what}") }
            line()
            assertEquals(
                listOf("light globalColors.text.warning", "light button.outlined.colors.borderFocused", "light checkbox.metrics.iconContentGap",
                    "dark globalColors.text.warning", "dark globalColors.outlines.focusedError", "dark globalColors.outlines.error",
                    "dark checkbox.metrics.iconContentGap"),
                differ.map { it.what },
            )
            line("Result: the six values the finding lists differ as it says (the gap in both themes), and the other rows")
            line("agree. Reproduced for the tokens. A difference here is a difference in what the IDE component that calls")
            line("this getter is given; this run does not paint the IDE components, so it does not show how each one draws it.")
        }

    @Test
    fun darkOutlinedButtonBackgroundDiffersFromTheIde() =
        evidence("15-dark-outlined-background.txt", "Finding: dark outlined button background differs from the IDE theme") {
            val theme = Theme("themes/expUI/expUI_dark.theme.json")
            install(theme, keys)
            line("IDE, dark: Button.startBackground = ${theme.raw("Button.startBackground")}, Button.endBackground = ${theme.raw("Button.endBackground")}")
            line("  JBUI.CurrentTheme.Button.buttonColorStart() -> ${awtHex(JBUI.CurrentTheme.Button.buttonColorStart())}")
            line("  JBUI.CurrentTheme.Button.buttonColorEnd()   -> ${awtHex(JBUI.CurrentTheme.Button.buttonColorEnd())}")
            line("  (DarculaButtonUI.paintDecorations fills a non-default button with getButtonPaint, a gradient from")
            line("  getButtonColorStart() to getButtonColorEnd(), which return these two getters; read in the 263.7307.200 bytecode.)")
            val j = jewel(true)
            line("Jewel, dark: button.outlined.colors.background = ${composeHex(j.background)}")
            line()
            line("Jewel's dark OutlinedButton drawn on a red (#FF0000) and on a #2B2D30 background, at density 1. Pixel (10, 12) is")
            line("inside the button, clear of its border and label:")
            val interiors = mutableListOf<String>()
            for (bg in listOf(Color(0xFFFF0000), Color(0xFF2B2D30))) {
                val image = renderCompose(120, 40) {
                    IntUiTheme(isDark = true) {
                        Box(Modifier.size(120.dp, 40.dp).background(bg).padding(4.dp)) {
                            OutlinedButton(onClick = {}) { Text("    ") }
                        }
                    }
                }
                line("  on ${composeHex(bg)}: interior ${image.at(10, 12)}")
                interiors += image.at(10, 12)
            }
            line()
            assertEquals("#2B2D30", awtHex(JBUI.CurrentTheme.Button.buttonColorStart()), "the IDE's start colour is an opaque #2B2D30")
            assertEquals("#2B2D30", awtHex(JBUI.CurrentTheme.Button.buttonColorEnd()), "the IDE's end colour is an opaque #2B2D30")
            assertEquals(0f, j.background.alpha)
            assertEquals(listOf("#FFFF0000", "#FF2B2D30"), interiors, "Jewel's interior shows the background behind it")
            line("Result: the IDE gives a dark button an opaque #2B2D30 fill; Jewel's dark outlined button is transparent, so")
            line("its interior shows whatever is behind it (red on red). On the default panel colour, #2B2D30, the two look")
            line("the same. The IDE side is the resolved token and the getter its painter calls, not a painted IDE button.")
        }
}
