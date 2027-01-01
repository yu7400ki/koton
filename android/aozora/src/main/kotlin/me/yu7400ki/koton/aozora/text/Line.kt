package me.yu7400ki.koton.aozora.text

import me.yu7400ki.koton.Emphasis
import me.yu7400ki.koton.ScriptPosition

/** How the characters of a line look. */
internal data class Style(
    val emphasis: Emphasis? = null,
    val isUnderlined: Boolean = false,
    val isBold: Boolean = false,
    val scale: Float = 1f,
    val script: ScriptPosition? = null,
    val isWarichu: Boolean = false,
    /** The same number for the characters that stand side by side across a vertical line, or null for the others. */
    val acrossLine: Int? = null
)

/**
 * A character of a line, an image in its place, or characters of an annotation.
 *
 * @param isInserted whether this comes from an annotation, and not from the text itself.
 * @param note the text of a note after this, such as what a character that cannot be shown looks like.
 */
internal class Cell(
    val text: String,
    var style: Style = Style(),
    val isInserted: Boolean = false,
    val image: ImageAnnotation? = null,
    val note: String? = null
)

internal enum class HeadingShape {
    /** On lines of its own. */
    Block,

    /** At the start of a line that the text continues. */
    RunIn,

    /** Across several lines, with the text beside it. */
    CutIn
}

/** @param level the level from 1 to 3. */
internal class HeadingKind(val level: Int, val shape: HeadingShape)

/** What stands on one line of the file. */
internal class Line {
    val cells = mutableListOf<Cell>()

    /** The ruby of ranges of [cells], in their order. */
    val rubies = mutableListOf<Pair<IntRange, String>>()

    /** The annotations about the lines that follow, or about the page. */
    val blockAnnotations = mutableListOf<String>()

    var heading: Pair<IntRange, HeadingKind>? = null
    var isCaption = false

    /** The distance of the line from the start of the page, in characters. */
    var indent: Float? = null

    /** The indices from which the characters stand at the end of the line, each with the distance from there. */
    val tails = mutableListOf<Pair<Int, Float>>()

    /** Returns the last range of cells with the text [target]. Inserted characters can stand in it. */
    fun rangeOf(target: String): IntRange? {
        val written = cells.indices.filterNot { cells[it].isInserted }
        val text = written.joinToString("") { cells[it].text }
        val start = if (target.isEmpty()) -1 else text.lastIndexOf(target)
        if (start < 0) return null
        val offsets = written.runningFold(0) { offset, index -> offset + cells[index].text.length }
        val first = offsets.indexOfLast { it <= start }
        val last = offsets.indexOfFirst { it >= start + target.length } - 1
        return written[first]..written[last]
    }

    fun restyle(range: IntRange, change: (Style) -> Style) = range.forEach { cells[it].style = change(cells[it].style) }

    /** Puts [inserted] before the cell at [index], or after the characters with one ruby that are around it. */
    fun insert(index: Int, inserted: Cell) {
        val around = rubies.firstOrNull { (range, _) -> range.first < index && index <= range.last }
        val place = around?.let { it.first.last + 1 } ?: index
        val move = { range: IntRange ->
            if (range.first >= place) range.first + 1..range.last + 1 else range
        }
        cells.add(place, inserted)
        rubies.replaceAll { (range, text) -> move(range) to text }
        heading = heading?.let { (range, kind) -> move(range) to kind }
        tails.replaceAll { (start, distance) -> (if (start > place) start + 1 else start) to distance }
    }

    /** Returns the cells of [range] with what belongs to them, as a line. */
    fun part(range: IntRange): Line {
        val part = Line()
        part.cells += cells.slice(range)
        part.isCaption = isCaption
        part.heading =
            heading
                ?.takeIf { (place, _) -> place.first >= range.first && place.last <= range.last }
                ?.let { (place, kind) -> place.first - range.first..place.last - range.first to kind }
        for ((base, text) in rubies) {
            if (base.first >= range.first && base.last <= range.last) {
                part.rubies += base.first - range.first..base.last - range.first to text
            }
        }
        for ((start, distance) in tails) if (start in range) part.tails += start - range.first to distance
        return part
    }

    /** Returns the line without the cells at [indices], which have no ruby. */
    fun without(indices: Set<Int>): Line {
        val rest = Line()
        val places = cells.indices.runningFold(0) { place, index -> if (index in indices) place else place + 1 }
        val move = { range: IntRange -> places[range.first] until places[range.last + 1] }
        rest.cells += cells.filterIndexed { index, _ -> index !in indices }
        rubies.mapTo(rest.rubies) { (range, text) -> move(range) to text }
        rest.heading = heading?.let { (range, kind) -> move(range) to kind }
        rest.isCaption = isCaption
        rest.indent = indent
        tails.mapTo(rest.tails) { (start, distance) -> places[start] to distance }
        return rest
    }

    companion object {
        /** Returns the lines as one, with a `\n` between them. */
        fun join(lines: List<Line>): Line {
            val joined = Line()
            for (line in lines) {
                if (joined.cells.isNotEmpty()) joined.cells += Cell("\n", isInserted = true)
                val start = joined.cells.size
                joined.cells += line.cells
                line.rubies.mapTo(joined.rubies) { (range, text) -> range.first + start..range.last + start to text }
                line.tails.mapTo(joined.tails) { (index, distance) -> index + start to distance }
            }
            return joined
        }
    }
}

private enum class CharacterKind { Kanji, Hiragana, Katakana, Letter, FullWidthLetter, Other }

/** Returns the start of the characters of one kind before the end of the line, which a ruby without a start is for. */
internal fun Line.startOfWord(): Int {
    val floor = maxOf(rubies.lastOrNull()?.let { it.first.last + 1 } ?: 0, tails.lastOrNull()?.first ?: 0)
    val kind = cells.lastOrNull()?.let(::kindOf)
    if (kind == null || cells.size <= floor || kind == CharacterKind.Other) return cells.size - 1
    return (cells.size downTo floor + 1).first { it == floor + 1 || kindOf(cells[it - 2]) != kind } - 1
}

private fun kindOf(cell: Cell): CharacterKind {
    if (cell.isInserted) return CharacterKind.Other
    val character = cell.text.codePointAt(0)
    return when {
        Character.isIdeographic(character) || cell.text in "々仝〆〇ヶ※〻$UNKNOWN_CHARACTER" -> CharacterKind.Kanji
        character in 0x3041..0x3096 || cell.text in "ゝゞ" -> CharacterKind.Hiragana
        cell.text != "・" && (character in 0x30A1..0x30FE || character in 0x31F0..0x31FF) -> CharacterKind.Katakana
        (character < 0x250 && Character.isLetterOrDigit(character)) || cell.text in "#-&'," -> CharacterKind.Letter
        Character.isLetterOrDigit(character) || cell.text in "－＆’，．" -> CharacterKind.FullWidthLetter
        else -> CharacterKind.Other
    }
}
