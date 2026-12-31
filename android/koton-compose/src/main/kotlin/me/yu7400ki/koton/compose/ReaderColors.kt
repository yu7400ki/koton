package me.yu7400ki.koton.compose

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color

/**
 * The colors of a reader. Colors with the same values are equal.
 *
 * The colors of a selection and its handles are those of `LocalTextSelectionColors`, which the theme of Material sets.
 *
 * @param text the color of the characters.
 * @param background the color of the page.
 * @param noteMark the color of the marks of notes in the text. The default is that of the text.
 */
@Immutable
public class ReaderColors(
    /** The color of the characters. */
    public val text: Color,
    /** The color of the page. */
    public val background: Color,
    /** The color of the marks of notes in the text. */
    public val noteMark: Color = text
) {
    private val values get() = listOf(text, background, noteMark)

    override fun equals(other: Any?): Boolean = other is ReaderColors && values == other.values

    override fun hashCode(): Int = values.hashCode()

    override fun toString(): String = "ReaderColors(text=$text, background=$background, noteMark=$noteMark)"
}
