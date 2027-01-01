package me.yu7400ki.koton.aozora.text

import me.yu7400ki.koton.Emphasis
import me.yu7400ki.koton.ScriptPosition

/** A number in an annotation. */
internal const val NUMBER = "[0-9０-９〇一二三四五六七八九十]+"

private val emphases =
    mapOf(
        "傍点" to Emphasis.Sesame,
        "白ゴマ傍点" to Emphasis.WhiteSesame,
        "丸傍点" to Emphasis.BlackCircle,
        "白丸傍点" to Emphasis.WhiteCircle,
        "黒三角傍点" to Emphasis.BlackTriangle,
        "白三角傍点" to Emphasis.WhiteTriangle,
        "二重丸傍点" to Emphasis.Bullseye,
        "蛇の目傍点" to Emphasis.Fisheye,
        // koton has no mark with the form of `×`.
        "ばつ傍点" to Emphasis.Sesame
    )

/** The kinds of lines, which koton has only one of. */
private val underlines = setOf("傍線", "二重傍線", "鎖線", "破線", "波線")

private val size = Regex("^(?:($NUMBER)段階)?(大き|小さ)な文字$")
private val heading = Regex("^(同行|窓)?([大中小])見出し$")

/** Returns how the annotation [name] changes characters, or null when it is not about how they look. */
internal fun styleChangeOf(name: String): ((Style) -> Style)? {
    emphases[name]?.let { mark -> return { it.copy(emphasis = mark) } }
    scaleOf(name)?.let { scale -> return { it.copy(scale = scale) } }
    return when (name) {
        in underlines -> { style -> style.copy(isUnderlined = true) }

        "太字" -> { style -> style.copy(isBold = true) }

        "行右小書き", "上付き小文字", "上付き" -> { style -> style.copy(script = ScriptPosition.Superscript) }

        "行左小書き", "下付き小文字", "下付き" -> { style -> style.copy(script = ScriptPosition.Subscript) }

        // Without a form for these, the characters stay as they are.
        "斜体", "横組み", "罫囲み" -> { style -> style }

        else -> null
    }
}

/** Returns the font size of an annotation such as `２段階大きな文字`, as a multiple of that of the text. */
internal fun scaleOf(name: String): Float? = size.find(name)?.let { match ->
    val (number, direction) = match.destructured
    val steps = numberOf(number) ?: 1
    if (direction == "大き") minOf(1 + 0.2f * steps, 2f) else maxOf(1 - 0.12f * steps, 0.6f)
}

/** Returns the name without its number, which the end of a range leaves out. */
internal fun nameOfRange(name: String): String = size.find(name)?.let { "${it.groupValues[2]}な文字" } ?: name

internal fun headingOf(name: String): HeadingKind? = heading.find(name)?.let { match ->
    val (shape, level) = match.destructured
    HeadingKind(
        level = "大中小".indexOf(level) + 1,
        shape =
            when (shape) {
                "同行" -> HeadingShape.RunIn
                "窓" -> HeadingShape.CutIn
                else -> HeadingShape.Block
            }
    )
}

private val distanceFromEnd = Regex("^地(?:から|より)($NUMBER)字(?:上げ|アキ|あき)$")

/** Returns the distance from the end of the line in an annotation such as `地付き` and `地から２字上げ`. */
internal fun distanceFromEndOf(name: String): Float? = if (name == "地付き" || name == "地寄せ") {
    0f
} else {
    distanceFromEnd.find(name)?.let { numberOf(it.groupValues[1])?.toFloat() }
}

private val correction = Regex("底本では|初出では|本文では|はママ|^ママ」?$|の誤記")

/** Whether an annotation is about how the text differs from the book, which readers do not need. */
internal fun isAboutSource(annotation: String): Boolean = correction.containsMatchIn(annotation)

/** An annotation about the characters before it: `［＃「target」は…］`, `［＃「target」に…］`, or `［＃「target」の左に…］`. */
internal class TargetAnnotation(val target: String, val isOnLeft: Boolean, val text: String) {
    companion object {
        private val relation = Regex("^(の左に|に|は、?)")

        /** Returns the annotations in [text], which can have several with `、` between them. */
        fun parse(text: String): List<TargetAnnotation> {
            val end = endOfQuotation(text) ?: return emptyList()
            val relation = relation.find(text.substring(end)) ?: return emptyList()
            val rest = text.substring(end + relation.value.length)
            val next = rest.indexOf("、「").takeIf { it > 0 && endOfQuotation(rest.substring(it + 1)) != null }
            val first =
                TargetAnnotation(
                    target = text.substring(1, end - 1),
                    isOnLeft = relation.value == "の左に",
                    text = rest.substring(0, next ?: rest.length)
                )
            return listOf(first) + if (next == null) emptyList() else parse(rest.substring(next + 1))
        }

        /** Returns the index after the `」` that ends the quotation at the start of [text]. */
        private fun endOfQuotation(text: String): Int? {
            if (!text.startsWith("「")) return null
            var depth = 0
            for ((index, character) in text.withIndex()) {
                if (character == '「') depth += 1
                if (character == '」') depth -= 1
                if (depth == 0 && relation.containsMatchIn(text.substring(index + 1))) return index + 1
            }
            // The target can have a bracket without the other one.
            return Regex("」(?=の左に|に|は)").findAll(text).lastOrNull()?.let { it.range.last + 1 }
        }
    }
}
