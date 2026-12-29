package me.yu7400ki.koton

import android.graphics.RectF
import me.yu7400ki.koton.ffi.FfiBlock
import me.yu7400ki.koton.ffi.FfiEmphasis
import me.yu7400ki.koton.ffi.FfiLineRect
import me.yu7400ki.koton.ffi.FfiMetrics
import me.yu7400ki.koton.ffi.FfiOptions
import me.yu7400ki.koton.ffi.FfiPosition
import me.yu7400ki.koton.ffi.FfiRect
import me.yu7400ki.koton.ffi.FfiRun
import me.yu7400ki.koton.ffi.FfiWritingMode

internal fun Document.toFfi(): List<FfiBlock> = blocks.map { it.toFfi() }

private fun Block.toFfi(): FfiBlock = when (this) {
    is Block.Paragraph -> {
        FfiBlock.Paragraph(runs.map { it.toFfi(text.substring(it.start, it.end)) })
    }

    is Block.Image -> {
        FfiBlock.Image(width, height)
    }

    else -> {
        FfiBlock.PageBreak
    }
}

private fun TextRun.toFfi(text: String): FfiRun =
    FfiRun(text.replaceLoneSurrogates(), ruby?.text?.replaceLoneSurrogates(), emphasis?.toFfi())

internal fun EmphasisMark.toFfi(): FfiEmphasis = when (this) {
    EmphasisMark.Standard -> FfiEmphasis.STANDARD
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

internal fun LayoutOptions.toFfi(): FfiOptions = FfiOptions(fontSize, lineHeight)

internal fun WritingMode.toFfi(): FfiWritingMode = when (this) {
    WritingMode.HorizontalTb -> FfiWritingMode.HORIZONTAL_TB
    WritingMode.VerticalRl -> FfiWritingMode.VERTICAL_RL
}

internal fun FfiMetrics.toPublic(): LayoutMetrics =
    LayoutMetrics(fontSize, lineHeight, annotationBand, columnWidth, columnAscent)

/** Returns the position, which has no negative number. */
internal fun TextPosition.toFfi(): FfiPosition = FfiPosition(block.toUInt(), offset.toUInt())

internal fun FfiPosition.toPublic(): TextPosition = TextPosition(block.toInt(), offset.toInt())

internal fun FfiRect.toPublic(): RectF = RectF(left, top, right, bottom)

internal fun FfiLineRect.toPublic(): LineRect = LineRect(page.toInt(), line.toInt(), rect.toPublic())
