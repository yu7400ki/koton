package me.yu7400ki.koton

import android.graphics.RectF
import me.yu7400ki.koton.ffi.FfiAlignment
import me.yu7400ki.koton.ffi.FfiBlock
import me.yu7400ki.koton.ffi.FfiCaption
import me.yu7400ki.koton.ffi.FfiDocument
import me.yu7400ki.koton.ffi.FfiEmphasis
import me.yu7400ki.koton.ffi.FfiEndAlignment
import me.yu7400ki.koton.ffi.FfiHeading
import me.yu7400ki.koton.ffi.FfiImage
import me.yu7400ki.koton.ffi.FfiLineAdjustment
import me.yu7400ki.koton.ffi.FfiLineRect
import me.yu7400ki.koton.ffi.FfiMetrics
import me.yu7400ki.koton.ffi.FfiNoteMark
import me.yu7400ki.koton.ffi.FfiNotePlacement
import me.yu7400ki.koton.ffi.FfiOptions
import me.yu7400ki.koton.ffi.FfiParagraph
import me.yu7400ki.koton.ffi.FfiParagraphFormat
import me.yu7400ki.koton.ffi.FfiPosition
import me.yu7400ki.koton.ffi.FfiRect
import me.yu7400ki.koton.ffi.FfiReplacement
import me.yu7400ki.koton.ffi.FfiRubyPart
import me.yu7400ki.koton.ffi.FfiRun
import me.yu7400ki.koton.ffi.FfiScriptPosition
import me.yu7400ki.koton.ffi.FfiTable
import me.yu7400ki.koton.ffi.FfiTableRules
import me.yu7400ki.koton.ffi.FfiTextOrientation
import me.yu7400ki.koton.ffi.FfiUnderline
import me.yu7400ki.koton.ffi.FfiWritingMode

/**
 * The form of [document] for the layout.
 *
 * @throws KotonException when a count, a level, or the index of a note is not in its range.
 */
internal class ConvertedDocument(document: Document) {
    /** The images, each of which has its index as its id. */
    val images: List<Block.Image>

    val native: FfiDocument

    init {
        val images = mutableListOf<Block.Image>()
        native =
            FfiDocument(
                blocks = document.blocks.toFfi(null, images),
                notes = document.notes.mapIndexed { index, note -> note.blocks.toFfi(index, images) }
            )
        this.images = images
    }
}

/** Returns the blocks of the body or of [note], and adds their images to [images]. */
private fun List<Block>.toFfi(note: Int?, images: MutableList<Block.Image>): List<FfiBlock> =
    mapIndexed { index, block ->
        when (block) {
            is Block.Paragraph -> FfiBlock.Paragraph(block.toFfi(TextPosition(index, 0, note), images))
            is Block.Image -> FfiBlock.Image(block.toFfi(images))
            is Block.Table -> FfiBlock.Table(block.toFfi(TextPosition(index, 0, note), images))
            else -> FfiBlock.PageBreak
        }
    }

private fun Block.Image.toFfi(images: MutableList<Block.Image>): FfiImage {
    images += this
    return FfiImage(images.lastIndex.toUInt(), width, height, spansColumns)
}

private fun Block.Table.toFfi(start: TextPosition, images: MutableList<Block.Image>): FfiTable {
    val rows =
        List(rowCount) { row ->
            List(columnCount) { column ->
                val cell = checkNotNull(cell(row, column))
                cell.paragraph.toFfi(TextPosition(start.block, cell.start, start.note), images)
            }
        }
    return FfiTable(
        headerRows = rows.take(headerRows),
        rows = rows.drop(headerRows),
        headerColumns = headerColumns.toCount("headerColumns", start),
        alignments = alignments.map { it.toFfi() },
        scale = scale,
        rules = rules.toFfi(),
        spansColumns = spansColumns
    )
}

/** Returns the form of the paragraph, whose text starts at [start]. */
private fun Block.Paragraph.toFfi(start: TextPosition, images: MutableList<Block.Image>): FfiParagraph = FfiParagraph(
    runs = runs.map { it.toFfi(text.substring(it.start, it.end), images) },
    heading =
        givenHeading?.let {
            FfiHeading(it.level.toCount("level", start, UByte.MAX_VALUE.toInt()).toUByte(), it.end.toUInt())
        },
    caption = caption?.toFfi(),
    format = format.toFfi(start),
    noteMarks =
        noteMarks.map {
            val note = it.note.toCount("note", TextPosition(start.block, start.offset + it.offset, start.note))
            FfiNoteMark(it.offset.toUInt(), it.text.replaceLoneSurrogates(), note)
        },
    endAlignments = endAlignments.map { FfiEndAlignment(it.offset.toUInt(), it.indent) }
)

private fun ParagraphFormat.toFfi(position: TextPosition): FfiParagraphFormat = FfiParagraphFormat(
    font = font?.replaceLoneSurrogates(),
    scale = scale,
    lineHeightRatio = lineHeightRatio,
    lineSpan = lineSpan?.toCount("lineSpan", position),
    indent = indent,
    endIndent = endIndent,
    firstIndent = firstIndent,
    restIndent = restIndent,
    alignment = alignment?.toFfi(),
    isCutIn = isCutIn,
    spansColumns = spansColumns,
    linesBefore = linesBefore.toCount("linesBefore", position),
    linesAfter = linesAfter.toCount("linesAfter", position)
)

private fun Int.toCount(name: String, position: TextPosition, max: Int = Int.MAX_VALUE): UInt {
    if (this !in 0..max) {
        throw invalidDocument("`$name` cannot be $this", position)
    }
    return toUInt()
}

private fun TextRun.toFfi(text: String, images: MutableList<Block.Image>): FfiRun = FfiRun(
    text = text.replaceLoneSurrogates(),
    font = font?.replaceLoneSurrogates(),
    scale = scale,
    scriptPosition = scriptPosition?.toFfi(),
    isWarichu = isWarichu,
    ruby =
        ruby?.pairs.orEmpty().map { (base, ruby) ->
            FfiRubyPart(base.replaceLoneSurrogates(), ruby.replaceLoneSurrogates())
        },
    emphasis = emphasis?.toFfi(),
    underline = underline?.toFfi(),
    orientation = orientation?.toFfi(),
    images = this.images.map { (text, image) -> FfiReplacement(text.replaceLoneSurrogates(), image.toFfi(images)) }
)

internal fun ScriptPosition.toFfi(): FfiScriptPosition = when (this) {
    ScriptPosition.Superscript -> FfiScriptPosition.SUPERSCRIPT
    ScriptPosition.Subscript -> FfiScriptPosition.SUBSCRIPT
}

internal fun Caption.toFfi(): FfiCaption = when (this) {
    Caption.OfPrevious -> FfiCaption.OF_PREVIOUS
    Caption.OfNext -> FfiCaption.OF_NEXT
}

internal fun TableRules.toFfi(): FfiTableRules = when (this) {
    TableRules.Rows -> FfiTableRules.ROWS
    TableRules.Header -> FfiTableRules.HEADER
    TableRules.Grid -> FfiTableRules.GRID
    TableRules.None -> FfiTableRules.NONE
}

internal fun Emphasis.toFfi(): FfiEmphasis = when (this) {
    Emphasis.Standard -> FfiEmphasis.STANDARD
    Emphasis.Sesame -> FfiEmphasis.SESAME
    Emphasis.WhiteSesame -> FfiEmphasis.WHITE_SESAME
    Emphasis.Bullet -> FfiEmphasis.BULLET
    Emphasis.WhiteBullet -> FfiEmphasis.WHITE_BULLET
    Emphasis.BlackCircle -> FfiEmphasis.BLACK_CIRCLE
    Emphasis.WhiteCircle -> FfiEmphasis.WHITE_CIRCLE
    Emphasis.Bullseye -> FfiEmphasis.BULLSEYE
    Emphasis.Fisheye -> FfiEmphasis.FISHEYE
    Emphasis.BlackTriangle -> FfiEmphasis.BLACK_TRIANGLE
    Emphasis.WhiteTriangle -> FfiEmphasis.WHITE_TRIANGLE
}

internal fun Underline.toFfi(): FfiUnderline = when (this) {
    Underline.Solid -> FfiUnderline.SOLID
}

internal fun TextOrientation.toFfi(): FfiTextOrientation = when (this) {
    TextOrientation.Upright -> FfiTextOrientation.UPRIGHT
    TextOrientation.Sideways -> FfiTextOrientation.SIDEWAYS
    TextOrientation.Combined -> FfiTextOrientation.COMBINED
}

/** Replaces each surrogate without its counterpart by U+FFFD, which has the same length. */
internal fun String.replaceLoneSurrogates(): String {
    val isLone = { index: Int ->
        val character = this[index]
        when {
            character.isHighSurrogate() -> getOrNull(index + 1)?.isLowSurrogate() != true
            character.isLowSurrogate() -> getOrNull(index - 1)?.isHighSurrogate() != true
            else -> false
        }
    }
    if (indices.none(isLone)) {
        return this
    }
    return String(CharArray(length) { if (isLone(it)) '\uFFFD' else this[it] })
}

internal fun LayoutOptions.toFfi(): FfiOptions = FfiOptions(
    fontSize = fontSize,
    lineHeight = lineHeight,
    alignment = alignment.toFfi(),
    lineAdjustment = lineAdjustment.toFfi(),
    hangingPunctuation = hangingPunctuation,
    notePlacement = notePlacement.toFfi(),
    noteScale = noteScale,
    noteIndent = noteIndent
)

internal fun NotePlacement.toFfi(): FfiNotePlacement = when (this) {
    NotePlacement.End -> FfiNotePlacement.END
    NotePlacement.AfterParagraph -> FfiNotePlacement.AFTER_PARAGRAPH
    NotePlacement.PageEnd -> FfiNotePlacement.PAGE_END
    NotePlacement.Hidden -> FfiNotePlacement.HIDDEN
}

internal fun TextAlignment.toFfi(): FfiAlignment = when (this) {
    TextAlignment.Justify -> FfiAlignment.JUSTIFY
    TextAlignment.Start -> FfiAlignment.START
    TextAlignment.Center -> FfiAlignment.CENTER
    TextAlignment.End -> FfiAlignment.END
}

internal fun LineAdjustment.toFfi(): FfiLineAdjustment = when (this) {
    LineAdjustment.LeastChange -> FfiLineAdjustment.LEAST_CHANGE
    LineAdjustment.ShrinkFirst -> FfiLineAdjustment.SHRINK_FIRST
}

internal fun WritingMode.toFfi(): FfiWritingMode = when (this) {
    WritingMode.HorizontalTb -> FfiWritingMode.HORIZONTAL_TB
    WritingMode.VerticalRl -> FfiWritingMode.VERTICAL_RL
}

internal fun FfiMetrics.toPublic(): LayoutMetrics =
    LayoutMetrics(fontSize, lineHeight, annotationBand, characterBand, characterAscent)

/** Returns the position, which has no negative number. */
internal fun TextPosition.toFfi(): FfiPosition = FfiPosition(note?.toUInt(), block.toUInt(), offset.toUInt())

internal fun FfiPosition.toPublic(): TextPosition = TextPosition(block.toInt(), offset.toInt(), note?.toInt())

internal fun FfiRect.toPublic(): RectF = RectF(left, top, right, bottom)

internal fun FfiLineRect.toPublic(): LineRect = LineRect(page.toInt(), line.toInt(), rect)
