package me.yu7400ki.koton.compose

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color

/**
 * The colors of a reader. Colors with the same values are equal.
 *
 * @param text the color of the characters.
 * @param background the color of the page, which also covers the text at the edges of scrolled text.
 */
@Immutable
public class ReaderColors(
    /** The color of the characters. */
    public val text: Color,
    /** The color of the page. */
    public val background: Color
) {
    override fun equals(other: Any?): Boolean =
        other is ReaderColors && text == other.text && background == other.background

    override fun hashCode(): Int = text.hashCode() * 31 + background.hashCode()

    override fun toString(): String = "ReaderColors(text=$text, background=$background)"
}
