package me.yu7400ki.koton.compose

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.layout
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.constrainHeight
import kotlin.math.floor
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.FontSpec
import me.yu7400ki.koton.KotonException
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.pager.ReaderPagerLabels

/**
 * Shows the note at [note] of [document] alone, in horizontal lines as long as its width and with the font size of
 * [style]. It scrolls when it is higher than its space. A change of [note] shows the start of the other note.
 *
 * It fills the width that it is given, and is as high as the note. It needs a limit of its height, which a parent that
 * scrolls vertically does not give.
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
    val start = TextPosition(0, 0, note)
    val state = rememberDocumentReaderState(document.contentKey, start)
    var shownNote by rememberSaveable(document.contentKey) { mutableIntStateOf(note) }
    if (shownNote != note) {
        SideEffect {
            shownNote = note
            state.requestScrollTo(start)
        }
    }
    val control = selection?.let { rememberSelectionControl(state, it, selectionLabels.names()) { ObscuredEdges.None } }
    if (selection != null) {
        SideEffect {
            selection.moveTo(document)
            // What was selected in another note ends with it.
            selection.range?.let { if (it.start.note != note) selection.clear() }
        }
        LaunchedEffect(selection) { selection.forgetRequests() }
    }
    val height by remember(state) { derivedStateOf { heightOf(state) } }
    val look =
        TextLook(
            colors = colors,
            image = image,
            selection = control,
            notes = rememberNoteControl(state, noteLabels.names(), onNoteMarkTap)
        )
    LaidOutText(
        document = document,
        font = font,
        state = state,
        style = style.copy(mode = ReaderMode.HorizontalScroll),
        framePolicy = NoteFramePolicy,
        contentInsets = WindowInsets(0),
        modifier = modifier.asHighAs(height),
        note = note
    ) { insets ->
        val presses = if (control != null) Modifier.selectsText(control) else Modifier
        if (control != null) ClearsSelectionOnBack(control)
        Box(Modifier.fillMaxSize().background(colors.background).then(presses)) {
            val text = state.textOf(document)
            val error = state.failure
            val substituted = state.substituted
            when {
                error != null -> failure(error, state::retry)

                substituted != null -> SubstituteText(substituted, firstBlock = 0, look)

                text is ScrolledText ->
                    ReaderScroll(state, text, look, insets, ReaderPagerLabels.Default, onCenterTap = null, end = null)
            }
        }
        control?.openMenu?.let { Box(Modifier.fillMaxSize()) { selectionMenu(it) } }
    }
}

/** Lines as long as the space. The annotations of the first one are at its top. */
private object NoteFramePolicy : ReaderFramePolicy by ReaderFramePolicy.Default {
    override fun Density.scrollFrame(space: ReaderSpace): ScrollFrame = with(space) {
        ScrollFrame(
            characters = floor(width / fontSize).toInt().coerceAtLeast(1),
            top = maxOf(lineHeight - fontSize, fontSize / 2)
        )
    }
}

/** Returns the height of the text of [state] with its spaces, or null when it takes all of the height. */
private fun heightOf(state: DocumentReaderState): Int? = when {
    state.failure != null || state.substituted != null -> null

    // Without any height, the text would not be laid out.
    else -> (state.shownText as? ScrolledText)?.height ?: 1
}

/** Makes a part as high as [height], or as high as it can be with null. */
private fun Modifier.asHighAs(height: Int?): Modifier = layout { measurable, constraints ->
    check(constraints.hasBoundedWidth && constraints.hasBoundedHeight) {
        "The note needs a limit of its width and its height. A parent that scrolls gives it none in its direction."
    }
    val size = Constraints.fixed(constraints.maxWidth, constraints.constrainHeight(height ?: constraints.maxHeight))
    val placeable = measurable.measure(size)
    layout(placeable.width, placeable.height) { placeable.place(0, 0) }
}
