package me.yu7400ki.koton.compose

import androidx.compose.runtime.Immutable
import me.yu7400ki.koton.pager.ReaderPagerLabels

/**
 * What screen readers say of a reader, and the message about a failed copy. The labels of koton are in the language of
 * the device, which is Japanese or English. Devices in other languages use the English ones.
 *
 * Labels with the same values are equal.
 *
 * @param pager the names of the zones that take taps. The default is [ReaderPagerLabels.Default].
 * @param content the names of content without words. The default is [ReaderContentLabels.Default].
 * @param notes the words for the marks of notes. The default is [ReaderNoteLabels.Default].
 * @param selection the names of the actions that select text, and the message about a failed copy. The default is
 * [ReaderSelectionLabels.Default].
 */
@Immutable
public class ReaderLabels(
    /** The names of the zones that take taps. */
    public val pager: ReaderPagerLabels = ReaderPagerLabels.Default,
    /** The names of content without words. */
    public val content: ReaderContentLabels = ReaderContentLabels.Default,
    /** The words for the marks of notes. */
    public val notes: ReaderNoteLabels = ReaderNoteLabels.Default,
    /** The names of the actions that select text, and the message about a failed copy. */
    public val selection: ReaderSelectionLabels = ReaderSelectionLabels.Default
) {
    private val values get() = listOf(pager, content, notes, selection)

    override fun equals(other: Any?): Boolean = other is ReaderLabels && values == other.values

    override fun hashCode(): Int = values.hashCode()

    override fun toString(): String = "ReaderLabels(pager=$pager, content=$content, notes=$notes, selection=$selection)"

    public companion object {
        /** The labels of koton in the language of the device. */
        public val Default: ReaderLabels = ReaderLabels()
    }
}
