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
 * @param lineHeight the distance between the starts of two lines. One that is less than [fontSize] is an error of the
 * layout. The default is 1.7 times [fontSize].
 * @param alignment where the lines end.
 * @param lineAdjustment how the lines of [TextAlignment.Justify] reach their end.
 * @param hangingPunctuation whether a comma or a full stop may stand beyond the end of a line of [TextAlignment.Justify].
 * @param notePlacement where the notes stand.
 * @param noteScale the font size of the notes among the body as a multiple of that of the body.
 * @param noteIndent the space before every line of the notes among the body as a multiple of the font size of the body.
 * The default is 0 for [NotePlacement.PageEnd] and 2 for the others.
 */
class LayoutOptions(
    val fontSize: Float,
    val lineHeight: Float = fontSize * 1.7f,
    val alignment: TextAlignment = TextAlignment.Justify,
    val lineAdjustment: LineAdjustment = LineAdjustment.LeastChange,
    val hangingPunctuation: Boolean = true,
    val notePlacement: NotePlacement = NotePlacement.End,
    val noteScale: Float = 0.8f,
    val noteIndent: Float = if (notePlacement == NotePlacement.PageEnd) 0f else 2f
) {
    private val values
        get() =
            listOf(
                fontSize,
                lineHeight,
                alignment,
                lineAdjustment,
                hangingPunctuation,
                notePlacement,
                noteScale,
                noteIndent
            )

    override fun equals(other: Any?): Boolean = other is LayoutOptions && other.values == values

    override fun hashCode(): Int = values.hashCode()
}

/** Where the notes of a document stand. */
enum class NotePlacement {
    /** After the body. */
    End,

    /** After the paragraph with the first mark of the note. The notes without a mark are after the body. */
    AfterParagraph,

    /**
     * At the end of the page with the first mark of the note, below a line: at the bottom of horizontal text, and at the
     * left of vertical text. The lines that do not fit are on the pages that follow. The notes without a mark are after
     * the body, and so are all in a continuous frame.
     *
     * On a page with columns, the note is at the end of the column with the mark, and the note of a mark in a block
     * across all columns is in the first column after the block.
     */
    PageEnd,

    /** Nowhere in the layout. [LoadedFont.layOutNote] lays a note out alone. */
    Hidden
}

/** Where the lines of a paragraph end. */
enum class TextAlignment {
    /** At the same place, except the last line of each paragraph. */
    Justify,

    /** Wherever the characters end that have their natural spaces. */
    Start,

    /** As far from the end as the line starts from the start. The characters have their natural spaces. */
    Center,

    /** At the same place. The characters have their natural spaces, and a line starts wherever they start. */
    End
}

/** How a line changes the spaces between its characters to reach its end. */
enum class LineAdjustment {
    /** The spaces shrink or grow, whichever changes them less. The spaces of punctuation stay more even. */
    LeastChange,

    /**
     * The spaces shrink when that is enough, and grow only when it is not. More characters keep their natural
     * distance.
     */
    ShrinkFirst
}

/** The area to set text in. Two frames with equal values are equal. */
class LayoutFrame private constructor(val writingMode: WritingMode, private val native: FfiFrame) {
    override fun equals(other: Any?): Boolean = other is LayoutFrame && other.native == native

    override fun hashCode(): Int = native.hashCode()

    /** Whether the lines are on one surface and not on pages. */
    val isContinuous: Boolean get() = native is FfiFrame.Continuous

    /**
     * Divides each page into [count] columns with [gap] between them. The characters of [grid] are then those of a
     * column. A continuous frame stays the same.
     *
     * [gap] is a multiple of the font size of the options, and not a length like those of [page]. A page of that kind has
     * fewer columns when [count] of them would not hold a character each, besides the place for punctuation that hangs.
     */
    fun withColumns(count: Int, gap: Float = 2f): LayoutFrame = when (native) {
        is FfiFrame.Page -> LayoutFrame(writingMode, native.copy(columns = count, columnGap = gap))
        is FfiFrame.Grid -> LayoutFrame(writingMode, native.copy(columns = count, columnGap = gap))
        is FfiFrame.Continuous -> this
    }

    internal fun toFfi(): FfiFrame = native

    companion object {
        /**
         * Pages of [width] by [height] pixels that hold as many lines and characters as fit. When punctuation may hang,
         * the last half of an em of the length of the lines is the place for it.
         *
         * A page has the lines of the largest [grid] that fits it. The square frames of the Japanese characters of the
         * last line are on the page. The parts of Latin letters below their baseline, such as that of `g`, can stand
         * beyond its edge: at the bottom in horizontal lines, and at the left in vertical ones, by about 0.15 em in usual
         * fonts. Draw into the margin around the page, without a clip at its size, to keep them whole.
         */
        fun page(mode: WritingMode, width: Float, height: Float): LayoutFrame =
            LayoutFrame(mode, FfiFrame.Page(mode.toFfi(), width, height, columns = 1, columnGap = 0f))

        /**
         * Pages of exactly [lines] lines of [characters] full-width characters. The Latin letters of the last line can
         * stand beyond the edge of the page as in [page].
         */
        fun grid(mode: WritingMode, characters: Int, lines: Int): LayoutFrame = LayoutFrame(
            mode,
            FfiFrame.Grid(mode.toFfi(), characters, lines, columns = 1, columnGap = 0f)
        )

        /**
         * One surface of horizontal lines of [lineLength] pixels. When punctuation may hang, the last half of an em is the
         * place for it.
         */
        fun continuous(lineLength: Float): LayoutFrame =
            LayoutFrame(WritingMode.HorizontalTb, FfiFrame.Continuous(lineLength))
    }
}
