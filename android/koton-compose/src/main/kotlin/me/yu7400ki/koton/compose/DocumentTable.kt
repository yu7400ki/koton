package me.yu7400ki.koton.compose

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.FontSpec
import me.yu7400ki.koton.KotonException
import me.yu7400ki.koton.TextPosition

/**
 * Shows the table that has [position] alone, in horizontal lines and with its columns as wide as their text. It scrolls
 * in both directions when it is larger than its space.
 *
 * It starts at the row of [position]. When [position] changes, it goes to the row of the new one, in the same table or in
 * another one.
 *
 * It fills the width that it is given, and is as high as the table. It needs a limit of its height, which a parent that
 * scrolls vertically does not give. It has almost no height until the text is laid out. [DocumentNote] describes what that
 * means for a `Dialog`.
 *
 * @param document the text that has the table.
 * @param position a place in the table, such as the one that `onTableTap` of [DocumentReader] gives. Its row is shown
 * from the first column on. Another block at this place is shown from there with lines as long as the width.
 * @param font the font of all characters.
 * @param modifier applied to the whole table.
 * @param selection what the user selects in the table. With null, the default, the text cannot be selected.
 * @param style the size and the distances of the text. The direction is not used. The default is
 * [ReaderStyle.Default].
 * @param colors the colors of the text and what is behind it. The default is [ReaderDefaults.colors].
 * @param noteLabels what screen readers say of the marks of notes. The default is [ReaderNoteLabels.Default].
 * @param selectionLabels the message about a failed copy. The default is [ReaderSelectionLabels.Default].
 * @param onNoteMarkTap called with the index of the note for a tap on its mark. Null, the default, leaves these taps
 * alone.
 * @param image shows an image in its area. The default is [ReaderDefaults.Image].
 * @param selectionMenu shows what the user can do with the selected text, over the whole table. The default is
 * [ReaderDefaults.SelectionMenu].
 * @param failure shown when the font or the layout failed. The second argument tries again. The default is
 * [ReaderDefaults.Failure].
 */
@Composable
public fun DocumentTable(
    document: Document,
    position: TextPosition,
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
    val block =
        remember(document, position) {
            Alone.Block(document.nearest(position).run { TextPosition(block, 0, note) })
        }
    AloneText(
        document,
        block,
        position,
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
