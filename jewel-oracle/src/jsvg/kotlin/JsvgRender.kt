// The patched icon cells drawn as the IDE's Swing side draws them (#56): through the IntelliJ Platform's SVG loader
// (`com.intellij.ui.svg.loadSvg` in util-ui), which parses with JSVG and hands every element's attributes to a
// colour patcher. The patcher applies the operations as the platform's Swing frontend does (`ProxySvgAttributePatcher`
// in platform/icons-impl/intellij/.../rendering/Convertors.kt at idea/263.7307.200).
//
// This is a reference, not the parity oracle: Jewel stays the oracle. rune-intui/tests/jsvg_patched.rs compares
// Ruwel's cells with these files, and records where Jewel and the Swing side disagree.
//
// Usage: ./gradlew renderJsvg -PoutDir=<dir>. Writes <theme>_<cell>_<scale>x.png for each cell, theme and scale.
import com.intellij.platform.icons.impl.patchers.SvgPatchOperation
import com.intellij.platform.icons.impl.patchers.SvgPatchOperation.Operation
import com.intellij.platform.icons.impl.patchers.writeSvgAttribute
import com.intellij.ui.svg.SvgAttributePatcher
import com.intellij.ui.svg.loadSvg
import com.intellij.util.SVGLoader
import java.io.File
import javax.imageio.ImageIO

private const val SETTINGS = "expui/general/settings.svg"
private const val SETTINGS_DARK = "expui/general/settings_dark.svg"

private fun op(name: String, value: String?, operation: Operation, expected: String? = null, negated: Boolean = false) =
    SvgPatchOperation(name, value, expected != null, negated, expected, operation)

/**
 * The cells: the five of the icons fixture (rune-intui/parity/src/fixtures/icons.rs, PATCHED), with the operations
 * DefaultSvgPatcherDesigner builds for them, and `remove_only`, a plain `remove("fill")`, which shows whether the root
 * element is patched.
 */
private val cells: List<Pair<String, List<SvgPatchOperation>>> = listOf(
    "replace" to listOf(op("fill", "#3574F0", Operation.Replace, expected = "#6c707e")),
    "unless" to listOf(op("fill", "#DB3B4B", Operation.Replace, expected = "none", negated = true)),
    "alpha" to listOf(op("fill", "#3574F080", Operation.Replace, expected = "none", negated = true)),
    "remove" to listOf(op("fill", null, Operation.Remove), op("fill", "#3574F0", Operation.Add)),
    "add" to listOf(op("stroke", "#DB3B4B", Operation.Add), op("stroke-width", "1", Operation.Add)),
    "remove_only" to listOf(op("fill", null, Operation.Remove)),
)

/** `ProxySvgAttributePatcher.patchColors`: the operations, in order, on one element's attributes. */
private fun patch(operations: List<SvgPatchOperation>, attributes: MutableMap<String, String>) {
    val write = { name: String, value: String ->
        writeSvgAttribute(name, value, { n, v -> attributes[n] = v }, { attributes.remove(it) })
    }
    for (operation in operations) {
        when (operation.operation) {
            Operation.Add -> if (!attributes.containsKey(operation.attributeName)) write(operation.attributeName, operation.value!!)
            Operation.Replace ->
                if (attributes.containsKey(operation.attributeName) &&
                    (!operation.conditional || operation.matches(attributes[operation.attributeName]) != operation.negatedCondition)
                ) {
                    write(operation.attributeName, operation.value!!)
                }
            Operation.Remove ->
                if (!operation.conditional || operation.matches(attributes[operation.attributeName]) != operation.negatedCondition) {
                    attributes.remove(operation.attributeName)
                }
            Operation.Set -> write(operation.attributeName, operation.value!!)
        }
    }
}

private fun provider(operations: List<SvgPatchOperation>) = object : SVGLoader.SvgElementColorPatcherProvider {
    override fun attributeForPath(path: String): SvgAttributePatcher = object : SvgAttributePatcher {
        override fun patchColors(attributes: MutableMap<String, String>) = patch(operations, attributes)
    }

    override fun digest(): LongArray = longArrayOf(operations.hashCode().toLong())
}

fun main(args: Array<String>) {
    val out = File(args.firstOrNull() ?: error("usage: renderJsvg <outDir>")).apply { mkdirs() }
    val loader = Thread.currentThread().contextClassLoader
    for ((theme, file) in listOf("light" to SETTINGS, "dark" to SETTINGS_DARK)) {
        val bytes = loader.getResourceAsStream(file)?.readAllBytes() ?: error("$file is not on the classpath")
        for ((cell, operations) in cells) {
            for (scale in listOf(1, 2)) {
                val image = loadSvg(file, bytes.inputStream(), scale.toFloat(), null, provider(operations))
                ImageIO.write(image, "png", File(out, "${theme}_${cell}_${scale}x.png"))
            }
        }
    }
    println("wrote $out")
}
