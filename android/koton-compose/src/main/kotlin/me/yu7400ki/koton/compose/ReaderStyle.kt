package me.yu7400ki.koton.compose

import androidx.compose.runtime.Immutable
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.sp

/**
 * The choices that change the layout. Two styles with equal values are equal.
 *
 * @param mode the direction of the lines, and whether they are on pages or scroll. The default is
 * [ReaderMode.VerticalPages].
 * @param fontSize the size of the characters in `sp`. The default is 20.
 * @param lineHeightRatio the distance between the starts of two lines in relation to the font size. The default is 1.7.
 */
@Immutable
public class ReaderStyle(
    public val mode: ReaderMode = ReaderMode.VerticalPages,
    public val fontSize: TextUnit = 20.sp,
    public val lineHeightRatio: Float = 1.7f
) {
    /** Returns this style with the given values in place of its own. */
    public fun copy(
        mode: ReaderMode = this.mode,
        fontSize: TextUnit = this.fontSize,
        lineHeightRatio: Float = this.lineHeightRatio
    ): ReaderStyle = ReaderStyle(mode, fontSize, lineHeightRatio)

    private val values get() = listOf(mode, fontSize, lineHeightRatio)

    override fun equals(other: Any?): Boolean = other is ReaderStyle && other.values == values

    override fun hashCode(): Int = values.hashCode()

    override fun toString(): String = "ReaderStyle(mode=$mode, fontSize=$fontSize, lineHeightRatio=$lineHeightRatio)"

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
