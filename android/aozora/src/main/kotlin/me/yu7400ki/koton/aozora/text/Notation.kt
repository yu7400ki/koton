package me.yu7400ki.koton.aozora.text

import java.text.Normalizer

/** What a part of a line of the file stands for. */
internal sealed interface Notation {
    /** One character of the text. */
    class Character(val text: String) : Notation

    /** A character that Unicode does not have, or that the file does not name. */
    class UnknownCharacter(val description: String) : Notation

    /** An image in the place of a character. */
    class ImageCharacter(val image: ImageAnnotation) : Notation

    /** The start of the characters that the next [Ruby] belongs to. */
    data object RubyBase : Notation

    class Ruby(val text: String) : Notation

    /** An annotation of the people who typed the text: `［＃text］`. */
    class Annotation(val text: String) : Notation
}

/** The file name, the width, and the description in an annotation such as `［＃机の図（fig1.png、横320×縦240）入る］`. */
internal class ImageAnnotation(val file: String, val width: Int?, val description: String)

/** Splits a line into its notations. */
internal class NotationReader(private val characters: CharacterTables) {
    fun read(line: String): List<Notation> = buildList {
        var accents: IntRange? = null
        var index = 0
        while (index < line.length) {
            val annotation = annotationAt(line, index)
            val gaiji = if (line[index] == '※') annotationAt(line, index + 1) else null
            val ruby = if (line[index] == '《') line.indexOf('》', index) else -1
            val accent = if (accents != null && index in accents) characters.accentAt(line, index) else null
            val westernWords = if (line[index] == '〔') accentsAt(line, index) else null
            index +=
                when {
                    gaiji != null -> {
                        add(gaijiOf(gaiji))
                        gaiji.length + "※［＃］".length
                    }

                    annotation != null -> {
                        add(Notation.Annotation(annotation))
                        annotation.length + "［＃］".length
                    }

                    ruby >= 0 -> {
                        add(Notation.Ruby(plain(line.substring(index + 1, ruby))))
                        ruby + 1 - index
                    }

                    line[index] == '｜' && line.indexOf('《', index) >= 0 -> {
                        add(Notation.RubyBase)
                        1
                    }

                    westernWords != null -> {
                        accents = westernWords
                        // The ruby of Western words belongs to all of them.
                        if (line.startsWith("《", westernWords.last + 2)) add(Notation.RubyBase)
                        1
                    }

                    index - 1 == accents?.last -> 1

                    accent != null -> {
                        add(Notation.Character(accent.second))
                        accent.first.length
                    }

                    else -> addCharacter(line, index)
                }
        }
    }

    /** Returns the characters of [text] without annotations and ruby. */
    fun plain(text: String): String = read(text).joinToString("") {
        when (it) {
            is Notation.Character -> it.text
            is Notation.UnknownCharacter, is Notation.ImageCharacter -> UNKNOWN_CHARACTER
            else -> ""
        }
    }

    /** Appends the character at [index] and returns the length of its notation. */
    private fun MutableList<Notation>.addCharacter(line: String, index: Int): Int {
        for ((notation, mark) in repeatMarks) {
            if (line.startsWith(notation, index)) {
                mark.forEach { add(Notation.Character(it.toString())) }
                return notation.length
            }
        }
        val length = Character.charCount(line.codePointAt(index))
        add(Notation.Character(line.substring(index, index + length)))
        return length
    }

    /** Returns the text of the annotation that starts at [start]. An annotation can have others in it. */
    private fun annotationAt(line: String, start: Int): String? {
        if (!line.startsWith("［＃", start)) return null
        var depth = 0
        for (index in start until line.length) {
            if (line.startsWith("［＃", index)) depth += 1
            if (line[index] == '］') depth -= 1
            if (depth == 0) return line.substring(start + 2, index)
        }
        return null
    }

    /** Returns the places in the `〔〕` at [start], or null when they are brackets of the text around no accent. */
    private fun accentsAt(line: String, start: Int): IntRange? {
        val end = line.indexOf('〕', start)
        if (end < 0) return null
        val text = line.substring(start, end).replace(annotation, "")
        return if (text.indices.any { characters.accentAt(text, it) != null }) start + 1 until end else null
    }

    private fun gaijiOf(text: String): Notation {
        imageOf(text)?.let { return Notation.ImageCharacter(it) }
        val character =
            jisNumber.findAll(text).lastOrNull()?.destructured?.let { (plane, row, cell) ->
                characters.jisX0213(plane.toInt(), row.toInt(), cell.toInt())
            }
                ?: unicodeNumber
                    .find(text)
                    ?.run { groupValues[1].toInt(16) }
                    ?.takeIf { Character.isDefined(it) && it !in 0xD800..0xDFFF }
                    ?.let { String(Character.toChars(it)) }
                ?: describedCharacter(text)
        // The page and the line in the book follow the description.
        return character?.let(Notation::Character) ?: Notation.UnknownCharacter(text.replace(place, ""))
    }

    fun imageOf(annotation: String): ImageAnnotation? = image.find(annotation)?.let { match ->
        val (file, width) = match.destructured
        ImageAnnotation(file, numberOf(width), plain(annotation.substring(0, match.range.first)))
    }

    /** Returns the character that a description without a number tells by itself. */
    private fun describedCharacter(text: String): String? {
        oldKana.find(text)?.let { return it.groupValues[1] }
        voicedKana.find(text)?.let { match ->
            val (half, kana) = match.destructured
            return Normalizer.normalize(kana + if (half.isEmpty()) "\u3099" else "\u309A", Normalizer.Form.NFC)
        }
        repeatedMark.find(text)?.let { match ->
            val (mark, count) = match.destructured
            return (if (mark == "感嘆符") "！" else "？").repeat(numberOf(count)!!)
        }
        return null
    }

    private companion object {
        /** The marks that repeat two or more characters in vertical lines, whose halves koton joins. */
        val repeatMarks = listOf("／＼" to "〳〵", "／″＼" to "〴〵")
        val annotation = Regex("［＃.*?］")
        val jisNumber = Regex("""(?<![\d-])([12])-(\d{1,2})-(\d{1,2})(?![\d-])""")
        val unicodeNumber = Regex("""U\+([0-9A-Fa-f]{4,6})""")
        val place = Regex("""、[^、」]*\d[^、」]*$""")
        val oldKana = Regex("^変体(?:平)?仮名「?(.)")
        val voicedKana = Regex("^(半)?濁点付き(?:小書き)?[平片]仮名「?(.)")
        val repeatedMark = Regex("^(感嘆符|疑問符)([二三四五])つ")
        val image =
            Regex("""（?([\w\-.]+\.(?:png|jpe?g|gif))(?:、横([0-9０-９]+)×縦[0-9０-９]+)?""", RegexOption.IGNORE_CASE)
    }
}

/** What stands in the place of a character that Unicode does not have. */
internal const val UNKNOWN_CHARACTER = "〓"

/** Returns the text of the note for a character that the document cannot have. */
internal fun describeUnknown(description: String): String = "$UNKNOWN_CHARACTER　$description"

private const val KANJI_DIGITS = "〇一二三四五六七八九"

/** Reads a number in digits of either width or in kanji. */
internal fun numberOf(text: String): Int? {
    text.toIntOrNull()?.let { return it }
    if (text.isEmpty() || text.any { it !in "十$KANJI_DIGITS" }) return null
    val tens = if ('十' in text) text.substringBefore('十').ifEmpty { "一" } else ""
    val digits = tens + text.substringAfter('十').ifEmpty { "〇" }
    return digits.fold(0) { number, digit -> number * 10 + KANJI_DIGITS.indexOf(digit) }
}
