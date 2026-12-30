package me.yu7400ki.koton

import android.graphics.RectF
import me.yu7400ki.koton.ffi.FfiAlignment
import me.yu7400ki.koton.ffi.FfiBlock
import me.yu7400ki.koton.ffi.FfiCaption
import me.yu7400ki.koton.ffi.FfiEmphasis
import me.yu7400ki.koton.ffi.FfiHeading
import me.yu7400ki.koton.ffi.FfiImage
import me.yu7400ki.koton.ffi.FfiLineAdjustment
import me.yu7400ki.koton.ffi.FfiLineRect
import me.yu7400ki.koton.ffi.FfiMetrics
import me.yu7400ki.koton.ffi.FfiOptions
import me.yu7400ki.koton.ffi.FfiParagraph
import me.yu7400ki.koton.ffi.FfiParagraphFormat
import me.yu7400ki.koton.ffi.FfiPosition
import me.yu7400ki.koton.ffi.FfiRect
import me.yu7400ki.koton.ffi.FfiRubyPart
import me.yu7400ki.koton.ffi.FfiRun
import me.yu7400ki.koton.ffi.FfiTextOrientation
import me.yu7400ki.koton.ffi.FfiUnderline
import me.yu7400ki.koton.ffi.FfiWritingMode

/**
 * Returns the blocks. The id of an image is the index of its block.
 *
 * @throws KotonException when a count or a level is not in its range.
 */
internal fun Document.toFfi(): List<FfiBlock> = blocks.mapIndexed { index, block -> block.toFfi(index) }

private fun Block.toFfi(index: Int): FfiBlock = when (this) {
    is Block.Paragraph -> FfiBlock.Paragraph(toFfi(TextPosition(index, 0)))
    is Block.Image -> FfiBlock.Image(FfiImage(index.toUInt(), width, height))
    else -> FfiBlock.PageBreak
}

private fun Block.Paragraph.toFfi(position: TextPosition): FfiParagraph = FfiParagraph(
    runs = runs.map { it.toFfi(text.substring(it.start, it.end)) },
    heading =
        givenHeading?.let {
            FfiHeading(it.level.toCount("level", position, UByte.MAX_VALUE.toInt()).toUByte(), it.end.toUInt())
        },
    caption = caption?.toFfi(),
    format = format.toFfi(position)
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
    linesBefore = linesBefore.toCount("linesBefore", position),
    linesAfter = linesAfter.toCount("linesAfter", position)
)

private fun Int.toCount(name: String, position: TextPosition, max: Int = Int.MAX_VALUE): UInt {
    if (this !in 0..max) {
        throw invalidDocument("`$name` cannot be $this", position)
    }
    return toUInt()
}

private fun TextRun.toFfi(text: String): FfiRun = FfiRun(
    text = text.replaceLoneSurrogates(),
    font = font?.replaceLoneSurrogates(),
    scale = scale,
    ruby =
        ruby?.pairs.orEmpty().map { (base, ruby) ->
            FfiRubyPart(base.replaceLoneSurrogates(), ruby.replaceLoneSurrogates())
        },
    emphasis = emphasis?.toFfi(),
    underline = underline?.toFfi(),
    orientation = orientation?.toFfi()
)

internal fun Caption.toFfi(): FfiCaption = when (this) {
    Caption.OfPrevious -> FfiCaption.OF_PREVIOUS
    Caption.OfNext -> FfiCaption.OF_NEXT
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

internal fun LayoutOptions.toFfi(): FfiOptions =
    FfiOptions(fontSize, lineHeight, alignment.toFfi(), lineAdjustment.toFfi(), hangingPunctuation)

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
internal fun TextPosition.toFfi(): FfiPosition = FfiPosition(block.toUInt(), offset.toUInt())

internal fun FfiPosition.toPublic(): TextPosition = TextPosition(block.toInt(), offset.toInt())

internal fun FfiRect.toPublic(): RectF = RectF(left, top, right, bottom)

internal fun FfiLineRect.toPublic(): LineRect = LineRect(page.toInt(), line.toInt(), rect.toPublic())
