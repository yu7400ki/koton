package me.yu7400ki.koton

import me.yu7400ki.koton.ffi.FfiFrame

enum class WritingMode {
    /** Horizontal lines from top to bottom. */
    HorizontalTb,

    /** Vertical lines from right to left. */
    VerticalRl
}

/**
 * Lengths in pixels. Two options with equal values are equal.
 *
 * @param lineHeight the distance between the starts of two lines. The default is 1.7 times [fontSize].
 */
class LayoutOptions(val fontSize: Float, val lineHeight: Float = fontSize * 1.7f) {
    override fun equals(other: Any?): Boolean =
        other is LayoutOptions && other.fontSize == fontSize && other.lineHeight == lineHeight

    override fun hashCode(): Int = 31 * fontSize.hashCode() + lineHeight.hashCode()
}

/** The area to set text in. Two frames with equal values are equal. */
class LayoutFrame private constructor(val writingMode: WritingMode, private val native: FfiFrame) {
    override fun equals(other: Any?): Boolean = other is LayoutFrame && other.native == native

    override fun hashCode(): Int = native.hashCode()

    internal val isContinuous: Boolean get() = native is FfiFrame.Continuous

    internal fun toFfi(): FfiFrame = native

    companion object {
        /** Pages of [width] by [height] pixels that hold as many lines and characters as fit. */
        fun page(mode: WritingMode, width: Float, height: Float): LayoutFrame =
            LayoutFrame(mode, FfiFrame.Page(mode.toFfi(), width, height))

        /** Pages of exactly [lines] lines of [characters] full-width characters. */
        fun grid(mode: WritingMode, characters: Int, lines: Int): LayoutFrame =
            LayoutFrame(mode, FfiFrame.Grid(mode.toFfi(), characters.toCount(), lines.toCount()))

        /** One surface of horizontal lines of [lineLength] pixels. */
        fun continuous(lineLength: Float): LayoutFrame =
            LayoutFrame(WritingMode.HorizontalTb, FfiFrame.Continuous(lineLength))

        /** Turns a negative count into 0, which is as invalid. */
        private fun Int.toCount(): UInt = coerceAtLeast(0).toUInt()
    }
}
