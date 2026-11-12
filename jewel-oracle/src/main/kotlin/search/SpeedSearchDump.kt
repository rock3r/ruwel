// The speed-search dump (#221): Jewel's own matchers (jewel-foundation `search/`) run over a fixed
// corpus, and the JVM's character classes that they read, for Ruwel's port in
// rune-intui/src/ruwel/search/. Two files, both committed and compared with a fresh dump by
// SpeedSearchDumpTest:
//
// - parity/jewel_search/matches.json: the texts, the patterns and the matcher options. Every text is
//   matched with every pattern under every option; the file lists the combinations that match, with
//   their ranges in UTF-16 units, and every other combination is NoMatch.
// - rune-intui/src/ruwel/search/java_chars.rs: for each UTF-16 unit, what Kotlin's Char functions
//   that the matcher calls answer (isUpperCase, isLowerCase, isLetter, isDigit, isWhitespace,
//   Character.isIdeographic, the Unicode script for the kana rule) and its simple case mappings
//   (uppercaseChar, lowercaseChar). Rust's char tables differ from Java's in places, so the port
//   reads these instead.
//
// Usage: ./gradlew dumpSpeedSearch   (writes both files into the repository)
package search

import java.io.File
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.add
import kotlinx.serialization.json.addJsonArray
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import org.jetbrains.jewel.foundation.search.MatchingCaseSensitivity
import org.jetbrains.jewel.foundation.search.SpeedSearchMatcher

/**
 * The texts the corpus matches: identifiers, file names, sentences, separators, digits and non-ASCII text,
 * including Deseret, whose upper and lower case letters are pairs outside the BMP (𐐀 U+10400, 𐐨 U+10428).
 */
val CORPUS_TEXTS = listOf(
    "fooBar", "FooBar", "foo_bar", "foo-bar", "foo bar", "foboar", "an eye for an eye", "an Eye for an eye",
    "CurrentUser", "getCurrentUser", "XMLHttpRequest", "HTTPServer", "parseHTMLString", "IOException",
    "java.lang.String", "com.intellij.ui.SpeedSearch", "README.md", "build.gradle.kts", "Main.kt", "AppTest.kt",
    "icon_00.svg", "file_042.rs", "v2Release", "Release2024", "abc123def", "a1b2c3", "UTF8Decoder",
    "snake_case_name", "kebab-case-name", "SCREAMING_SNAKE", "mixed_Case-Name.ext", "(parenthesized) words",
    "path/to/file.txt", "C:\\Windows\\System32", "user@example.com", "100%", "price: \$42.00", "tab\tseparated",
    "  leading spaces", "trailing  ", "a:b+c.d-e_f", "lnHelper", "line", "naïve café", "Straße", "ÉCOLE",
    "İstanbul", "ǅemal", "ﬁle", "日本語テキスト", "カタカナとひらがな", "ﾊﾝｶｸ", "漢字かな混じり", "emoji 😀 face",
    "𝔘𝔫𝔦𝔠𝔬𝔡𝔢", "𐐀𐐨 Deseret 𐐨𐐀", "𐐨𐐩𐐪", "𐐀𐐁𐐂", "Ωmega", "ΣΊΣΥΦΟΣ", "Ⅻ roman", "١٢٣ arabic digits", "x", "Some text", "abcdef",
)

/** Patterns that every text is matched with, beside the ones made from each text. */
private val FIXED_PATTERNS = listOf(
    "*", " ", "*foo", "foo*", "f b", "fB", "FB", "fb", "cu", "CU", "Cu", "gcu", "XHR", "xmlhttp", "HTTPs", "io",
    "ioe", "j.l.S", "jls", "c.i.u", "rdm", "bgk", "v2", "2024", "123", "a1", "ss", "SS", "straße", "istanbul", "İ",
    "café", "cafe", "テキ", "かな", "😀", "𐐀", "𐐨", "𐐀𐐁", "𐐨𐐩", "Ω", "σ", "ǆ", "md", ".md", "_", "-", "eye", "Eye", "e*e", "s ", "ab ",
    "x".repeat(120),
)

/** The matcher options: the exact substring matcher, then the pattern matcher's. */
data class MatcherOptions(val pattern: Boolean, val ignoreCase: Boolean = true, val fromBeginning: Boolean = false,
                          val sensitivity: MatchingCaseSensitivity = MatchingCaseSensitivity.None, val ignoredSeparators: String = "") {
    fun matcher(p: String): SpeedSearchMatcher =
        if (pattern) SpeedSearchMatcher.patternMatcher(p, fromBeginning, sensitivity, ignoredSeparators)
        else SpeedSearchMatcher.exactSubstringMatcher(p, ignoreCase)

    fun toJson(): JsonObject = buildJsonObject {
        put("kind", if (pattern) "pattern" else "exact")
        if (pattern) {
            put("from_beginning", fromBeginning); put("sensitivity", sensitivity.name); put("ignored_separators", ignoredSeparators)
        } else put("ignore_case", ignoreCase)
    }
}

val CORPUS_OPTIONS = listOf(MatcherOptions(false, ignoreCase = true), MatcherOptions(false, ignoreCase = false)) +
    listOf(false, true).flatMap { b -> MatchingCaseSensitivity.entries.map { MatcherOptions(true, fromBeginning = b, sensitivity = it) } } +
    listOf(MatcherOptions(true, ignoredSeparators = "_-"), MatcherOptions(true, fromBeginning = true, ignoredSeparators = " ."))

/** The patterns made from one text: prefixes, humps, a subsequence, the wrong case, a wildcard middle and the whole. */
private fun patternsFrom(text: String): List<String> = buildList {
    val t = text.trim()
    if (t.isEmpty()) return@buildList
    for (n in 1..minOf(4, t.length)) add(t.substring(0, n))
    val humps = t.filterIndexed { i, c -> i == 0 || c.isUpperCase() || c.isDigit() || (i > 0 && !t[i - 1].isLetterOrDigit() && c.isLetterOrDigit()) }
    add(humps); add(humps.lowercase())
    add(t.filterIndexed { i, _ -> i % 2 == 0 }.take(6))
    add(t.take(5).map { if (it.isUpperCase()) it.lowercaseChar() else it.uppercaseChar() }.joinToString(""))
    if (t.length > 4) add("*" + t.substring(2, minOf(t.length, 5)))
    add(t); add(t + "q")
}

/** Whether `s` has a surrogate without its pair: a pattern cut through a pair, which UTF-8 and Rust can't hold. */
private fun hasLoneSurrogate(s: String): Boolean = s.indices.any { i ->
    (s[i].isHighSurrogate() && !(i + 1 < s.length && s[i + 1].isLowSurrogate())) ||
        (s[i].isLowSurrogate() && !(i > 0 && s[i - 1].isHighSurrogate()))
}

val CORPUS_PATTERNS: List<String> = (FIXED_PATTERNS + CORPUS_TEXTS.flatMap(::patternsFrom)).distinct().filterNot(::hasLoneSurrogate)

/** The corpus and every match: `cases` lists [text, pattern, option, [start, end, ...]] for each match. */
fun buildMatchesJson(): JsonObject = buildJsonObject {
    putJsonArray("texts") { CORPUS_TEXTS.forEach { add(it) } }
    putJsonArray("patterns") { CORPUS_PATTERNS.forEach { add(it) } }
    putJsonArray("options") { CORPUS_OPTIONS.forEach { add(it.toJson()) } }
    putJsonArray("cases") {
        for ((oi, o) in CORPUS_OPTIONS.withIndex()) for ((pi, p) in CORPUS_PATTERNS.withIndex()) {
            val m = o.matcher(p)
            for ((ti, t) in CORPUS_TEXTS.withIndex()) {
                val r = m.matches(t) as? SpeedSearchMatcher.MatchResult.Match ?: continue
                addJsonArray { add(ti); add(pi); add(oi); addJsonArray { r.ranges.forEach { add(it.first); add(it.last + 1) } } }
            }
        }
    }
}

/** The JSON text written to matches.json: one case per line, so a diff names the cases that changed. */
fun matchesText(doc: JsonObject = buildMatchesJson()): String = buildString {
    append("{\n")
    for (k in listOf("texts", "patterns", "options")) append("\"$k\": ").append(doc.getValue(k).toString()).append(",\n")
    append("\"cases\": [\n")
    val cases = doc.getValue("cases") as JsonArray
    cases.forEachIndexed { i, c -> append(c.toString()); append(if (i < cases.size - 1) ",\n" else "\n") }
    append("]\n}\n")
}

/** The flags of UTF-16 unit `c`, as Kotlin's Char functions answer them. */
private fun flags(c: Char): Int {
    val script = runCatching { Character.UnicodeScript.of(c.code) }.getOrNull()
    val scriptBits = when (script) {
        Character.UnicodeScript.HIRAGANA -> 1
        Character.UnicodeScript.KATAKANA -> 2
        Character.UnicodeScript.COMMON -> 3
        else -> 0
    }
    return (if (c.isUpperCase()) 1 else 0) or (if (c.isLowerCase()) 2 else 0) or (if (c.isLetter()) 4 else 0) or
        (if (c.isDigit()) 8 else 0) or (if (c.isWhitespace()) 16 else 0) or (if (Character.isIdeographic(c.code)) 32 else 0) or
        (scriptBits shl 6)
}

/** The Rust source of java_chars.rs: the flags as runs, and the case mappings that change a unit. */
fun javaCharsRust(): String = buildString {
    append("// Generated by `./gradlew dumpSpeedSearch` in jewel-oracle (search/SpeedSearchDump.kt), on ")
    append("Java ${Runtime.version().feature()}. Do not edit.\n")
    append("//\n// What Kotlin's Char functions answer for each UTF-16 unit, as Jewel's speed-search matcher reads them.\n")
    append("// FLAG_RUNS: (first unit, flags) for each run of units with the same flags; flags are UPPER 1, LOWER 2,\n")
    append("// LETTER 4, DIGIT 8, WHITESPACE 16, IDEOGRAPHIC 32, and the script in bits 6-7 (0 other, 1 Hiragana,\n")
    append("// 2 Katakana, 3 Common). UPPER_MAP and LOWER_MAP: (unit, uppercaseChar or lowercaseChar) where it differs.\n")
    append("// SUPP_UPPER_MAP and SUPP_LOWER_MAP: (code point, Character.toUpperCase or toLowerCase) above the BMP,\n")
    append("// where it differs, for String.regionMatches(ignoreCase), which compares code points.\n\n")
    val runs = mutableListOf<Pair<Int, Int>>()
    for (u in 0..0xFFFF) { val f = flags(u.toChar()); if (runs.isEmpty() || runs.last().second != f) runs += u to f }
    append("pub(super) static FLAG_RUNS: [(u16, u8); ${runs.size}] = [\n")
    runs.chunked(8).forEach { line -> append("    ").append(line.joinToString(" ") { (u, f) -> "(0x%04X, %d),".format(u, f) }).append("\n") }
    append("];\n\n")
    for ((name, map) in listOf("UPPER_MAP" to { c: Char -> c.uppercaseChar() }, "LOWER_MAP" to { c: Char -> c.lowercaseChar() })) {
        val pairs = (0..0xFFFF).map { it.toChar() }.filter { map(it) != it }.map { it.code to map(it).code }
        append("pub(super) static $name: [(u16, u16); ${pairs.size}] = [\n")
        pairs.chunked(8).forEach { line -> append("    ").append(line.joinToString(" ") { (a, b) -> "(0x%04X, 0x%04X),".format(a, b) }).append("\n") }
        append("];\n\n")
    }
    // Java's String.regionMatches(ignoreCase) compares supplementary code points by case too.
    for ((name, map) in listOf("SUPP_UPPER_MAP" to { c: Int -> Character.toUpperCase(c) }, "SUPP_LOWER_MAP" to { c: Int -> Character.toLowerCase(c) })) {
        val pairs = (0x10000..0x10FFFF).filter { map(it) != it }.map { it to map(it) }
        append("pub(super) static $name: [(u32, u32); ${pairs.size}] = [\n")
        pairs.chunked(6).forEach { line -> append("    ").append(line.joinToString(" ") { (a, b) -> "(0x%05X, 0x%05X),".format(a, b) }).append("\n") }
        append("];\n\n")
    }
}

/** Where the two files live, under the repository root. */
const val MATCHES_PATH = "parity/jewel_search/matches.json"
const val JAVA_CHARS_PATH = "rune-intui/src/ruwel/search/java_chars.rs"

fun main(args: Array<String>) {
    val root = File(args.getOrElse(0) { ".." })
    for ((path, text) in listOf(MATCHES_PATH to matchesText(), JAVA_CHARS_PATH to javaCharsRust())) {
        val f = root.resolve(path)
        f.parentFile.mkdirs()
        f.writeText(text)
        println("wrote ${f.path}")
    }
}
