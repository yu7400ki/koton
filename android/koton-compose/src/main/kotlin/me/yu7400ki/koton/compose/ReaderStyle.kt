package me.yu7400ki.koton.compose

import androidx.compose.runtime.Immutable
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.sp
import me.yu7400ki.koton.LineAdjustment
import me.yu7400ki.koton.NotePlacement
import me.yu7400ki.koton.TextAlignment

/**
 * The choices that change the layout. Two styles with equal values are equal.
 *
 * @param mode the direction of the lines, and whether they are on pages or scroll. The default is
 * [ReaderMode.VerticalPages].
 * @param fontSize the size of the characters in `sp`. The layout fails for another unit. The default is 20.
 * @param lineHeightRatio the distance between the starts of two lines in relation to the font size, which is 1 or more.
 * The layout fails for another value. The default is 1.7.
 * @param alignment where the lines end. The default is [TextAlignment.Justify].
 * @param lineAdjustment how the lines of [TextAlignment.Justify] reach their end. The default is
 * [LineAdjustment.LeastChange].
 * @param hangingPunctuation whether a comma or a full stop may stand beyond the end of a line of
 * [TextAlignment.Justify]. The default is true.
 * @param notePlacement where the notes stand. The default is [NotePlacement.End].
 * @param noteScale the font size of the notes among the body as a multiple of that of the body. The default is 0.8.
 * @param noteIndent the space before every line of the notes among the body as a multiple of the font size of the body.
 * With null, the default, it is 0 for [NotePlacement.PageEnd] and 2 for the others.
 */
@Immutable
public class ReaderStyle(
    public val mode: ReaderMode = ReaderMode.VerticalPages,
    public val fontSize: TextUnit = 20.sp,
    public val lineHeightRatio: Float = 1.7f,
    public val alignment: TextAlignment = TextAlignment.Justify,
    public val lineAdjustment: LineAdjustment = LineAdjustment.LeastChange,
    public val hangingPunctuation: Boolean = true,
    public val notePlacement: NotePlacement = NotePlacement.End,
    public val noteScale: Float = 0.8f,
    public val noteIndent: Float? = null
) {
    /** Returns this style with the given values in place of its own. */
    public fun copy(
        mode: ReaderMode = this.mode,
        fontSize: TextUnit = this.fontSize,
        lineHeightRatio: Float = this.lineHeightRatio,
        alignment: TextAlignment = this.alignment,
        lineAdjustment: LineAdjustment = this.lineAdjustment,
        hangingPunctuation: Boolean = this.hangingPunctuation,
        notePlacement: NotePlacement = this.notePlacement,
        noteScale: Float = this.noteScale,
        noteIndent: Float? = this.noteIndent
    ): ReaderStyle = ReaderStyle(
        mode,
        fontSize,
        lineHeightRatio,
        alignment,
        lineAdjustment,
        hangingPunctuation,
        notePlacement,
        noteScale,
        noteIndent
    )

    private val values
        get() = listOf(
            mode,
            fontSize,
            lineHeightRatio,
            alignment,
            lineAdjustment,
            hangingPunctuation,
            notePlacement,
            noteScale,
            noteIndent
        )

    override fun equals(other: Any?): Boolean = other is ReaderStyle && other.values == values

    override fun hashCode(): Int = values.hashCode()

    override fun toString(): String = "ReaderStyle(mode=$mode, fontSize=$fontSize, lineHeightRatio=$lineHeightRatio, " +
        "alignment=$alignment, lineAdjustment=$lineAdjustment, hangingPunctuation=$hangingPunctuation, " +
        "notePlacement=$notePlacement, noteScale=$noteScale, noteIndent=$noteIndent)"

    /** Styles to start from. */
    public companion object {
        /** The style with the default of each value. */
        public val Default: ReaderStyle = ReaderStyle()
    }
}

/** The direction of the lines and the way through them. */
public enum class ReaderMode {
    /** Vertical lines on pages that turn from right to left. */
    VerticalPages,

    /** Horizontal lines on pages that turn from left to right. */
    HorizontalPages,

    /** Horizontal lines that scroll down. */
    HorizontalScroll
}
