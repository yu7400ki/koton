package me.yu7400ki.koton.compose

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.FontSpec
import me.yu7400ki.koton.KotonException
import me.yu7400ki.koton.TextPosition

/**
 * Shows the note at [note] of [document] alone, in horizontal lines as long as its width and with the font size of
 * [style]. It scrolls when it is higher than its space. A change of [note] shows the start of the other note.
 *
 * It fills the width that it is given, and is as high as the note. It needs a limit of its height, which a parent that
 * scrolls vertically does not give.
 *
 * It has almost no height until the text is laid out. Android can go on to show a window that grows just after its first
 * frame cut at the first size, so make the content of a `Dialog` around it fill the window, as [ReaderDefaults.Note] does.
 *
 * @param document the text that has the note.
 * @param note the index of the note in [Document.notes].
 * @param font the font of all characters.
 * @param modifier applied to the whole note.
 * @param selection what the user selects in the note. With null, the default, the text cannot be selected.
 * @param style the size and the distances of the text. The direction is not used. The default is
 * [ReaderStyle.Default].
 * @param colors the colors of the text and what is behind it. The default is [ReaderDefaults.colors].
 * @param noteLabels what screen readers say of the marks of other notes. The default is [ReaderNoteLabels.Default].
 * @param selectionLabels the message about a failed copy. The default is [ReaderSelectionLabels.Default].
 * @param onNoteMarkTap called with the index of the other note for a tap on its mark. Null, the default, leaves these
 * taps alone.
 * @param image shows an image in its area. The default is [ReaderDefaults.Image].
 * @param selectionMenu shows what the user can do with the selected text, over the whole note. The default is
 * [ReaderDefaults.SelectionMenu].
 * @param failure shown when the font or the layout failed. The second argument tries again. The default is
 * [ReaderDefaults.Failure].
 */
@Composable
public fun DocumentNote(
    document: Document,
    note: Int,
    font: FontSpec,
    modifier: Modifier = Modifier,
    selection: ReaderSelection? = null,
    style: ReaderStyle = ReaderStyle.Default,
    colors: ReaderColors = ReaderDefaults.colors(),
    noteLabels: ReaderNoteLabels = ReaderNoteLabels.Default,
    selectionLabels: ReaderSelectionLabels = ReaderSelectionLabels.Default,
    onNoteMarkTap: ((note: Int) -> Unit)? = null,
    image: @Composable (Block.Image) -> Unit = { ReaderDefaults.Image(it, colors) },
    selectionMenu: @Composable (SelectedText) -> Unit = { ReaderDefaults.SelectionMenu(it) },
    failure: @Composable (KotonException, retry: () -> Unit) -> Unit = { error, retry ->
        ReaderDefaults.Failure(error, retry, colors)
    }
) {
    AloneText(
        document,
        Alone.Note(note),
        position = TextPosition(0, 0, note),
        font,
        modifier,
        selection,
        style,
        colors,
        noteLabels,
        selectionLabels,
        onNoteMarkTap,
        image,
        selectionMenu,
        failure
    )
}
