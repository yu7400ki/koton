package me.yu7400ki.koton.compose

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.res.stringResource

/**
 * What screen readers say of the marks of notes. `%s` in a label stands for the characters of the mark. A null label is
 * that of koton in the language of the device, which is Japanese or English. Devices in other languages use the English
 * one.
 *
 * Labels with the same values are equal.
 *
 * @param noteMark what stands for the mark in the text. The default of null is "(note %s)".
 * @param openNote the action that shows the note. The default of null is "Open note %s".
 * @param backToNoteMark the action that moves from a note to its first mark. The default of null is
 * "Go back to the text of note %s".
 */
@Immutable
public class ReaderNoteLabels(
    /** What stands for the mark in the text. */
    public val noteMark: String? = null,
    /** The action that shows the note. */
    public val openNote: String? = null,
    /** The action that moves from a note to its first mark. */
    public val backToNoteMark: String? = null
) {
    private val values get() = listOf(noteMark, openNote, backToNoteMark)

    override fun equals(other: Any?): Boolean = other is ReaderNoteLabels && values == other.values

    override fun hashCode(): Int = values.hashCode()

    override fun toString(): String =
        "ReaderNoteLabels(noteMark=$noteMark, openNote=$openNote, backToNoteMark=$backToNoteMark)"

    public companion object {
        /** The labels of koton in the language of the device. */
        public val Default: ReaderNoteLabels = ReaderNoteLabels()
    }
}

/** What a reader says of the marks of notes in the language of the reader. `%s` stands for a mark. */
internal data class NoteNames(val noteMark: String, val openNote: String, val backToNoteMark: String)

@Composable
internal fun ReaderNoteLabels.names(): NoteNames = NoteNames(
    noteMark = noteMark ?: stringResource(R.string.koton_compose_note_mark),
    openNote = openNote ?: stringResource(R.string.koton_compose_open_note),
    backToNoteMark = backToNoteMark ?: stringResource(R.string.koton_compose_back_to_note_mark)
)

/** Returns this label with [mark] in the place of `%s`. */
internal fun String.withMark(mark: String): String = replace("%s", mark)
