// Icons: Jewel's new-API Icon drawing IntelliJ Platform icons from the pinned icons JAR, in a light
// row and a dark row. Rune side: rune-intui/parity/src/fixtures/icons.rs. Scenarios: scenarios/icons/.
//
// Jewel reads _dark and @2x files, and the size variant of the exact size an icon is drawn at. The
// "settings20" cell turns size variants off, as Ruwel's `Icons::icon` never uses them. Ruwel also
// checks the file cells against explicit expected files in rune-intui/tests/icons_render.rs.
//
// The last two rows draw checkbox and radio icons through Jewel's classic Icon(key), which applies
// the theme's icon data (path overrides and palette) the way Jewel's own Checkbox does.
package fixtures

import com.intellij.platform.icons.design.SvgPatcherDesigner
import com.intellij.platform.icons.design.dp as idp
import com.intellij.platform.icons.design.px as ipx
import com.intellij.platform.icons.modifiers.IconModifier
import com.intellij.platform.icons.design.IconAlign
import com.intellij.platform.icons.design.IconDesigner
import com.intellij.platform.icons.design.badge
import com.intellij.platform.icons.design.circle
import com.intellij.platform.icons.design.rectangle
import com.intellij.platform.icons.design.sRGB
import com.intellij.platform.icons.modifiers.cutoutMargin
import com.intellij.platform.icons.modifiers.forceDarkVariant
import com.intellij.platform.icons.modifiers.forceLightVariant
import com.intellij.platform.icons.modifiers.stroke
import com.intellij.platform.icons.iconDescriptor
import com.intellij.platform.icons.modifiers.align
import com.intellij.platform.icons.modifiers.alpha
import com.intellij.platform.icons.modifiers.margin
import com.intellij.platform.icons.modifiers.scale
import com.intellij.platform.icons.modifiers.SizeVariantPolicy
import com.intellij.platform.icons.modifiers.sizeVariants
import com.intellij.platform.icons.scale.IconScale
import com.intellij.platform.icons.scale.fillArea
import com.intellij.platform.icons.scale.fitArea
import com.intellij.platform.icons.modifiers.patchSvg
import com.intellij.platform.icons.scale.factor
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonObjectBuilder
import org.jetbrains.jewel.foundation.theme.JewelTheme
import org.jetbrains.jewel.intui.standalone.theme.IntUiTheme
import org.jetbrains.jewel.ui.component.Icon
import org.jetbrains.jewel.ui.icon.PathIconKey
import org.jetbrains.jewel.ui.icon.iconKey
import org.jetbrains.jewel.ui.icons.AllIconsKeys
import org.jetbrains.jewel.ui.icon.tintColor
import org.jetbrains.jewel.foundation.ExperimentalJewelApi
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Color

object IconsFixture : Fixture {
    override val name = "icons"
    override val width = 264
    override val height = 928

    override val scenes = listOf(Scene("normal"))

    private const val SETTINGS = "expui/general/settings.svg"
    private const val ADD = "expui/general/add.svg"
    private const val BITMAP = "expui/remoteServers/resumeScaled.png"

    /** Key suffix, path and size in dp, in the same order as the Rune fixture's CELLS. */
    private val cells = listOf(
        Triple("settings16", SETTINGS, 16),
        Triple("settings20", SETTINGS, 20),
        Triple("sized20", SETTINGS, 20),
        Triple("add20", ADD, 20),
        Triple("bitmap", BITMAP, 16),
    )

    @Composable
    private fun Cells(theme: String) {
        Row(
            Modifier.fillMaxWidth().height(48.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            for ((suffix, path, size) in cells) {
                val key = "${theme}_$suffix"
                Box(Modifier.size(24.dp), contentAlignment = Alignment.Center) {
                    // The new-API Icon sizes itself from the icon (every icon here is 16 dp), so a
                    // larger cell scales it by a factor rather than through Modifier.size.
                    Icon(contentDescription = key, modifier = Modifier.testTag(key), scale = factor(size / 16f)) {
                        val modifier = if (suffix == "settings20") IconModifier.sizeVariants(SizeVariantPolicy.None) else IconModifier
                        image(path, IconsFixture::class.java.classLoader, modifier)
                    }
                }
            }
        }
    }

    /** The patched cells, in the same order and with the same operations as the Rune fixture's PATCHED. */
    private val patched: List<Pair<String, SvgPatcherDesigner.() -> Unit>> = listOf(
        "replace" to { replaceIfMatches("fill", "#6c707e", "#3574F0") },
        "unless" to { replaceUnlessMatches("fill", "none", "#DB3B4B") },
        "alpha" to { replaceUnlessMatches("fill", "none", "#3574F080") },
        "remove" to { remove("fill"); add("fill", "#3574F0") },
        "add" to { add("stroke", "#DB3B4B"); add("stroke-width", "1") },
    )

    @Composable
    private fun Patched(theme: String) {
        Row(
            Modifier.fillMaxWidth().height(48.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            for ((cell, patch) in patched) {
                val key = "${theme}_patch_$cell"
                Box(Modifier.size(24.dp), contentAlignment = Alignment.Center) {
                    Icon(contentDescription = key, modifier = Modifier.testTag(key)) {
                        image(SETTINGS, IconsFixture::class.java.classLoader, IconModifier.patchSvg(patch))
                    }
                }
            }
        }
    }

    /** The themed cells, as the Rune fixture's THEMED: the file name under each theme's laf folder. */
    private val themed = listOf("checkBox", "checkBoxSelected", "checkBoxSelectedFocused", "checkBoxDisabled", "radioSelected")

    @Composable
    private fun Themed(theme: String, folder: String) {
        Row(
            Modifier.fillMaxWidth().height(48.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            for (file in themed) {
                val key = "${theme}_theme_$file"
                Box(Modifier.size(24.dp), contentAlignment = Alignment.Center) {
                    Icon(
                        key = PathIconKey("com/intellij/ide/ui/laf/icons/$folder/$file.svg", IconsFixture::class.java),
                        contentDescription = key,
                        modifier = Modifier.testTag(key).size(24.dp),
                    )
                }
            }
        }
    }

    /** The layout cells (#67), in the same order and with the same modifiers as the Rune fixture's LAID_OUT. */
    private val laidOut: List<Triple<String, IconModifier, IconScale?>> = listOf(
        Triple("margin", IconModifier.margin(2.idp, 1.idp, 3.idp, 4.ipx), null),
        Triple("factor", IconModifier.scale(factor(1.25f)), null),
        Triple("fit", IconModifier.scale(fitArea(24.idp, 20.idp)), null),
        Triple("fill", IconModifier.scale(fillArea(24.idp, 20.idp)), null),
        Triple("icon_scale", IconModifier.margin(2.idp), factor(1.5f)),
        // The layer's slot is its own space, which its margins fill: bottom-right moves nothing.
        Triple("align", IconModifier.margin(2.idp).align(IconAlign.BottomRight), null),
    )

    @Composable
    private fun LaidOut() {
        Row(
            Modifier.fillMaxWidth().height(56.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            for ((cell, modifier, iconScale) in laidOut) {
                val key = "light_layout_$cell"
                Box(Modifier.size(32.dp), contentAlignment = Alignment.TopStart) {
                    Icon(contentDescription = key, modifier = Modifier.testTag(key), scale = iconScale) {
                        image(SETTINGS, IconsFixture::class.java.classLoader, modifier)
                    }
                }
            }
        }
    }

    private const val CLASS = "expui/nodes/class.svg"
    private const val HOUR = 3_600_000L

    /** The paint cells (#68), in the same order as the Rune fixture's PAINTED: alpha, then a red tint in each blend mode. */
    @OptIn(ExperimentalJewelApi::class)
    private val painted: List<Pair<String, IconModifier>> = listOf(
        "alpha" to IconModifier.alpha(0.5f),
        "src_in" to IconModifier.tintColor(Color(0xFFDB3B4B), BlendMode.SrcIn),
        "hue" to IconModifier.tintColor(Color(0xFFDB3B4B), BlendMode.Hue),
        "saturation" to IconModifier.tintColor(Color(0xFFDB3B4B), BlendMode.Saturation),
        "luminosity" to IconModifier.tintColor(Color(0xFFDB3B4B), BlendMode.Luminosity),
        "color" to IconModifier.tintColor(Color(0xFFDB3B4B), BlendMode.Color),
        "multiply" to IconModifier.tintColor(Color(0xFFDB3B4B), BlendMode.Multiply),
    )

    @Composable
    private fun Painted(theme: String) {
        Row(
            Modifier.fillMaxWidth().height(48.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            for ((cell, modifier) in painted) {
                val key = "${theme}_paint_$cell"
                Box(Modifier.size(24.dp), contentAlignment = Alignment.TopStart) {
                    Icon(contentDescription = key, modifier = Modifier.testTag(key)) {
                        image(CLASS, IconsFixture::class.java.classLoader, modifier)
                    }
                }
            }
        }
    }

    private val half = IconModifier.scale(factor(0.5f))

    /** The layered cells (#73), in the same order and with the same layers as the Rune fixture's layered_cells. */
    private val layered: List<Pair<String, IconDesigner.() -> Unit>> = listOf(
        "stack" to {
            image(SETTINGS, IconsFixture::class.java.classLoader)
            image(CLASS, IconsFixture::class.java.classLoader, half.align(IconAlign.BottomRight))
        },
        "fit_center" to {
            image(SETTINGS, IconsFixture::class.java.classLoader, IconModifier.scale(fitArea(24.idp, 16.idp)).align(IconAlign.Center))
        },
        "row" to {
            row {
                image(SETTINGS, IconsFixture::class.java.classLoader)
                spacer()
                image(CLASS, IconsFixture::class.java.classLoader, half.align(IconAlign.BottomLeft))
            }
        },
        "column" to {
            column {
                image(CLASS, IconsFixture::class.java.classLoader, half.align(IconAlign.TopCenter))
                image(SETTINGS, IconsFixture::class.java.classLoader)
            }
        },
        "box" to {
            box(IconModifier.margin(2.idp)) {
                image(SETTINGS, IconsFixture::class.java.classLoader)
                image(CLASS, IconsFixture::class.java.classLoader, half.align(IconAlign.TopRight))
            }
        },
        "nested" to {
            icon(
                iconDescriptor {
                    image(SETTINGS, IconsFixture::class.java.classLoader)
                    image(CLASS, IconsFixture::class.java.classLoader, half.align(IconAlign.BottomRight))
                },
                IconModifier.margin(2.idp, 2.idp, 0.idp, 0.idp).scale(factor(1.5f)),
            )
        },
    )

    /** The second layered row, as the Rune fixture's layered_cells_2: (key suffix, layers, scale of the whole icon). */
    @OptIn(ExperimentalJewelApi::class)
    private val layered2: List<Triple<String, IconDesigner.() -> Unit, IconScale?>> = listOf(
        Triple("scaled_row", {
            row(half) {
                image(SETTINGS, IconsFixture::class.java.classLoader)
                image(CLASS, IconsFixture::class.java.classLoader)
            }
        }, null),
        Triple("tinted_column", {
            column(IconModifier.tintColor(Color(0xFFDB3B4B), BlendMode.SrcIn)) {
                image(CLASS, IconsFixture::class.java.classLoader,
                    half.align(IconAlign.TopCenter).tintColor(Color(0xFF3574F0), BlendMode.SrcIn))
                image(SETTINGS, IconsFixture::class.java.classLoader)
            }
        }, null),
        Triple("icon_scale", {
            image(SETTINGS, IconsFixture::class.java.classLoader)
            image(CLASS, IconsFixture::class.java.classLoader, half.align(IconAlign.BottomRight))
        }, factor(1.5f)),
        // Areas that only shrink or only grow the image (#803).
        Triple("fit_at_most", { fitted(24, upscale = false, downscale = true) }, null),
        Triple("fit_at_least", { fitted(8, upscale = true, downscale = false) }, null),
        Triple("fit_grown", { fitted(24, upscale = true, downscale = false) }, null),
    )

    private fun IconDesigner.fitted(size: Int, upscale: Boolean, downscale: Boolean) {
        val area = fitArea(size.idp, size.idp, upscale = upscale, downscale = downscale)
        image(SETTINGS, IconsFixture::class.java.classLoader, IconModifier.scale(area))
    }

    /** The file cells (#803), as the Rune fixture's file_cells: (key suffix, layers, scale of the whole icon). */
    private val files: List<Triple<String, IconDesigner.() -> Unit, IconScale?>> = listOf(
        Triple("no_sizes", {
            row(IconModifier.sizeVariants(SizeVariantPolicy.None)) { image(SETTINGS, IconsFixture::class.java.classLoader) }
        }, factor(1.25f)),
        Triple("fitting", {
            image(SETTINGS, IconsFixture::class.java.classLoader, IconModifier.sizeVariants(SizeVariantPolicy.Fitting))
        }, factor(1.5f)),
        Triple("forced", {
            row(IconModifier.forceDarkVariant()) {
                image(SETTINGS, IconsFixture::class.java.classLoader)
                image(SETTINGS, IconsFixture::class.java.classLoader, IconModifier.forceLightVariant())
            }
        }, null),
        // assets/icon_sizes: an icon with a stroke version of its 20 pt size.
        Triple("sized_stroke", {
            image("icon_sizes/probe.svg", IconsFixture::class.java.classLoader, IconModifier.stroke(sRGB("#3574F0")))
        }, factor(1.25f)),
    )

    /** The shape cells (#74), as the Rune fixture's shape_cells: (key suffix, layers, scale of the whole icon). */
    private val shapes: List<Triple<String, IconDesigner.() -> Unit, IconScale?>> = listOf(
        Triple("circle", { shape(sRGB("#DB3B4B"), circle(4.idp)) }, null),
        Triple("rect", { shape(sRGB("#3574F0"), rectangle(10.idp, 6.idp), IconModifier.margin(1.idp)) }, null),
        Triple("badge", {
            image(SETTINGS, IconsFixture::class.java.classLoader)
            badge(sRGB("#DB3B4B"))
        }, null),
        Triple("badge_rect", {
            image(SETTINGS, IconsFixture::class.java.classLoader)
            badge(sRGB("#3574F0B3"), rectangle(6.idp, 4.idp), IconAlign.BottomLeft, 1.idp)
        }, null),
        Triple("cutout", {
            image(SETTINGS, IconsFixture::class.java.classLoader)
            shape(sRGB("#208A3C"), circle(3.idp), IconModifier.align(IconAlign.Center).cutoutMargin(1.5.idp))
        }, null),
        Triple("scaled_badge", {
            image(CLASS, IconsFixture::class.java.classLoader)
            badge(sRGB("#E08855"))
        }, factor(1.5f)),
    )

    private const val RUN = "expui/run/run.svg"
    private const val STOP = "expui/run/stop.svg"

    /** The stroke cells (#29), as the Rune fixture's stroke_cells. */
    private val strokes: List<Pair<String, IconDesigner.() -> Unit>> = listOf(
        "run" to { image(RUN, IconsFixture::class.java.classLoader, IconModifier.stroke(sRGB("#3574F0"))) },
        "settings" to { image(SETTINGS, IconsFixture::class.java.classLoader, IconModifier.stroke(sRGB("#DB3B4B"))) },
        "class" to { image(CLASS, IconsFixture::class.java.classLoader, IconModifier.stroke(sRGB("#208A3C"))) },
        "run_white" to { image(RUN, IconsFixture::class.java.classLoader, IconModifier.stroke(sRGB("#FFFFFF"))) },
        "row" to {
            row(IconModifier.stroke(sRGB("#E08855"))) {
                image(STOP, IconsFixture::class.java.classLoader)
                image(SETTINGS, IconsFixture::class.java.classLoader)
            }
        },
        "faded" to { image(SETTINGS, IconsFixture::class.java.classLoader, IconModifier.stroke(sRGB("#3574F0")).alpha(0.5f)) },
    )

    @Composable
    private fun Strokes(theme: String) {
        Row(
            Modifier.fillMaxWidth().height(56.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            for ((cell, design) in strokes) {
                val key = "${theme}_stroke_$cell"
                Box(Modifier.size(32.dp), contentAlignment = Alignment.TopStart) {
                    Icon(contentDescription = key, modifier = Modifier.testTag(key)) { design() }
                }
            }
        }
    }

    @Composable
    private fun Shapes(theme: String) {
        Row(
            Modifier.fillMaxWidth().height(56.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            for ((cell, design, iconScale) in shapes) {
                val key = "${theme}_shapes_$cell"
                Box(Modifier.size(32.dp), contentAlignment = Alignment.TopStart) {
                    Icon(contentDescription = key, modifier = Modifier.testTag(key), scale = iconScale) { design() }
                }
            }
        }
    }

    @Composable
    private fun Layered2() {
        Row(
            Modifier.fillMaxWidth().height(56.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            for ((cell, design, iconScale) in layered2) {
                val key = "light_layers_$cell"
                Box(Modifier.size(32.dp), contentAlignment = Alignment.TopStart) {
                    Icon(contentDescription = key, modifier = Modifier.testTag(key), scale = iconScale) { design() }
                }
            }
        }
    }

    @Composable
    private fun Layered() {
        Row(
            Modifier.fillMaxWidth().height(56.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            for ((cell, design) in layered) {
                val key = "light_layers_$cell"
                Box(Modifier.size(32.dp), contentAlignment = Alignment.TopStart) {
                    Icon(contentDescription = key, modifier = Modifier.testTag(key)) { design() }
                }
            }
        }
    }

    /** The key cells (#34), as the Rune fixture's KEY_CELLS: icons named by AllIconsKeys. */
    private val keys = listOf(
        "execute" to AllIconsKeys.Actions.Execute,
        "restore" to AllIconsKeys.Debugger.RestoreLayout,
        "gear" to AllIconsKeys.General.GearPlain,
        "suspend" to AllIconsKeys.Actions.Suspend,
        "external" to AllIconsKeys.Ide.External_link_arrow,
    )

    @Composable
    private fun Keys(theme: String) {
        Row(
            Modifier.fillMaxWidth().height(48.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            for ((cell, iconKey) in keys) {
                val key = "${theme}_key_$cell"
                Box(Modifier.size(24.dp), contentAlignment = Alignment.TopStart) {
                    Icon(contentDescription = key, modifier = Modifier.testTag(key)) { iconKey(iconKey) }
                }
            }
        }
    }

    /**
     * The animation cells (#33), as the Rune fixture's animation_cells. The animator reads the wall
     * clock, so each first frame lasts an hour and the capture shows it whenever it happens.
     */
    private val animations: List<Pair<String, IconDesigner.() -> Unit>> = listOf(
        "frames" to {
            animation {
                frame(HOUR) { image(SETTINGS, IconsFixture::class.java.classLoader, IconModifier.align(IconAlign.TopRight)) }
                frame(HOUR) {
                    row {
                        image(SETTINGS, IconsFixture::class.java.classLoader)
                        image(CLASS, IconsFixture::class.java.classLoader)
                    }
                }
            }
        },
        "badge" to {
            animation {
                frame(HOUR) {
                    image(CLASS, IconsFixture::class.java.classLoader)
                    badge(sRGB("#DB3B4B"))
                }
                frame(HOUR) { image(SETTINGS, IconsFixture::class.java.classLoader) }
            }
        },
    )

    @Composable
    private fun Animations() {
        Row(
            Modifier.fillMaxWidth().height(56.dp).background(JewelTheme.globalColors.panelBackground).padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            for ((cell, design) in animations) {
                val key = "light_animation_$cell"
                Box(Modifier.size(32.dp), contentAlignment = Alignment.TopStart) {
                    Icon(contentDescription = key, modifier = Modifier.testTag(key)) { design() }
                }
            }
            for ((cell, design, iconScale) in files) {
                val key = "light_files_$cell"
                Box(Modifier.size(32.dp), contentAlignment = Alignment.TopStart) {
                    Icon(contentDescription = key, modifier = Modifier.testTag(key), scale = iconScale) { design() }
                }
            }
        }
    }

    @Composable
    override fun Content() {
        Column(Modifier.fillMaxSize()) {
            IntUiTheme(isDark = false) { Cells("light") }
            IntUiTheme(isDark = true) { Cells("dark") }
            IntUiTheme(isDark = false) { Patched("light") }
            IntUiTheme(isDark = true) { Patched("dark") }
            IntUiTheme(isDark = false) { Themed("light", "intellij") }
            IntUiTheme(isDark = true) { Themed("dark", "darcula") }
            IntUiTheme(isDark = false) { LaidOut() }
            IntUiTheme(isDark = false) { Painted("light") }
            IntUiTheme(isDark = true) { Painted("dark") }
            IntUiTheme(isDark = false) { Layered() }
            IntUiTheme(isDark = false) { Layered2() }
            IntUiTheme(isDark = false) { Shapes("light") }
            IntUiTheme(isDark = true) { Shapes("dark") }
            IntUiTheme(isDark = false) { Strokes("light") }
            IntUiTheme(isDark = true) { Strokes("dark") }
            IntUiTheme(isDark = false) { Keys("light") }
            IntUiTheme(isDark = true) { Keys("dark") }
            IntUiTheme(isDark = false) { Animations() }
        }
    }

    override fun reset() {}

    override fun observe(into: JsonObjectBuilder) {}
}
