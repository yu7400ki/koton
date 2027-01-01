package me.yu7400ki.koton.compose

import androidx.activity.OnBackPressedDispatcherOwner
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalOnBackPressedDispatcherOwner
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.drawscope.DrawScope
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.FontSet
import me.yu7400ki.koton.FontSpec
import me.yu7400ki.koton.TextHit
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.pager.TapZones

/**
 * Shows [document] and lets the user read through it.
 *
 * It fills the space that it is given. The place in the text stays the same when the size, [font], or [style] changes.
 * Equal arguments do not lay the text out again.
 *
 * Screen readers read each paragraph and each cell of a table on a page without its ruby, and each image that has a
 * description. When they go on from the last one, the page turns or the text scrolls. A page or a screen with nothing
 * else to read has a name, which [labels] give.
 *
 * In a preview, and in a test on the JVM without the native library, plain text stands in for the layout.
 *
 * Names that start with `Document` are those of the composables that show a document, and of their state. Names that
 * start with `Reader` are those of what these composables take, such as [ReaderStyle], [ReaderColors], and
 * [ReaderSelection], and of [ReaderDefaults]. `ReaderPager` shows pages of any content.
 *
 * @param document the text and its images.
 * @param font the font of the text, or a [FontSet] of several fonts.
 * @param modifier applied to the whole reader.
 * @param state the place in the text. By default, the reader keeps one for the contents of [document]. When the text
 * comes after the first frame, a state for the id of the text is what restores the place in it.
 * @param selection what the user selects, in the colors of `LocalTextSelectionColors`. With null, the default, the text
 * cannot be selected. The back gesture ends the selection in an activity that is an [OnBackPressedDispatcherOwner], such as a `ComponentActivity`.
 * @param style the direction, the size, and the distances of the text. The default is [ReaderStyle.Default].
 * @param colors the colors of the text and the page. The default is [ReaderDefaults.colors].
 * @param framePolicy decides how many characters and lines a page holds, and where they stand. The default is
 * [ReaderFramePolicy.Default].
 * @param contentInsets the edges that the text at rest stays clear of, apart from those that a parent or [modifier] has
 * consumed. The default is [ReaderDefaults.contentInsets].
 * @param obscuredEdges what the app shows over the edges. By default, nothing covers them.
 * @param tapZones the parts of the width of a page that take taps. The default is [TapZones.Default].
 * @param labels what screen readers say of the reader, and the message about a failed copy. The default is Japanese or
 * English.
 * @param onCenterTap called for a tap in the middle of a page, or anywhere on scrolled text. Null, the default, leaves
 * these taps alone.
 * @param onTextLongPress called for a long press on a character. Null, the default, leaves long presses alone. With a
 * [selection], long presses select text instead.
 * @param onTableTap called with the nearest position in the table for a tap on it, except where [tapZones] turn pages.
 * With [TapZones.None] and in scrolled text, that is anywhere on the table. Null, the default, treats these taps like
 * others.
 * @param drawBehindText draws below the characters of a page or of the lines on the screen. The default draws nothing.
 * @param image draws an image in its area, between paragraphs or in the place of characters. The app finds the picture
 * by the [Block.Image.key] of [ImageScope.image]. The default, [ReaderDefaults.Image], draws no picture, but a frame
 * with the description.
 * @param imageHasControls whether [image] has parts that take taps. Screen readers find the parts of other images only
 * when the image has no description. The default is false.
 * @param selectionMenu shows what the user can do with the selected text, over the whole reader. It is shown while the
 * selection rests. The default is [ReaderDefaults.SelectionMenu].
 * @param note shows the note that a tap on its mark opens, over the text. Null treats these taps like others. The default
 * is [ReaderDefaults.Note].
 * @param loading shown until the first layout is ready. The default is [ReaderDefaults.Loading].
 * @param failure shown when the font or the layout failed. The default is
 * [ReaderDefaults.Failure].
 * @param pageOverlay drawn over the page of the given index, and moves with it. Scrolled text has none. The default is
 * empty.
 * @param end the content after the text. Below scrolled text, it is at least half as high as the reader, and at most as
 * high as the part of the reader below the bar at the top. When it scrolls by itself, call
 * [EndScope.ScreenReaderButtons] in the part that scrolls. After pages, screen readers go back to the text with
 * these buttons. Null, the default, ends the reader at the text.
 */
@Composable
public fun DocumentReader(
    document: Document,
    font: FontSpec,
    modifier: Modifier = Modifier,
    state: DocumentReaderState = rememberDocumentReaderState(document.contentKey),
    selection: ReaderSelection? = null,
    style: ReaderStyle = ReaderStyle.Default,
    colors: ReaderColors = ReaderDefaults.colors(),
    framePolicy: ReaderFramePolicy = ReaderFramePolicy.Default,
    contentInsets: WindowInsets = ReaderDefaults.contentInsets,
    obscuredEdges: () -> ObscuredEdges = { ObscuredEdges.None },
    tapZones: TapZones = TapZones.Default,
    labels: ReaderLabels = ReaderLabels.Default,
    onCenterTap: (() -> Unit)? = null,
    onTextLongPress: ((TextHit) -> Unit)? = null,
    onTableTap: ((position: TextPosition) -> Unit)? = null,
    drawBehindText: DrawScope.(VisibleText) -> Unit = {},
    image: @Composable ImageScope.() -> Unit = { ReaderDefaults.Image(this.image, colors) },
    imageHasControls: (Block.Image) -> Boolean = { false },
    selectionMenu: @Composable (SelectedText) -> Unit = { ReaderDefaults.SelectionMenu(it) },
    note: (@Composable NoteScope.() -> Unit)? = {
        ReaderDefaults.Note(
            document,
            this.note,
            font,
            ::close,
            selection = selection?.let { rememberReaderSelection() },
            style = style,
            colors = colors,
            labels = labels,
            image = image,
            selectionMenu = selectionMenu
        )
    },
    loading: @Composable () -> Unit = { ReaderDefaults.Loading(colors) },
    failure: @Composable FailureScope.() -> Unit = { ReaderDefaults.Failure(error, ::retry, colors) },
    pageOverlay: @Composable BoxScope.(page: Int) -> Unit = {},
    end: (@Composable EndScope.() -> Unit)? = null
) {
    val control =
        selection?.let {
            rememberSelectionControl(state, it, labels.selection.names(), across = null, obscuredEdges)
        }
    val contentKey = document.contentKey
    // The note that is open, and the content that has it.
    var opened by rememberSaveable { mutableStateOf<Pair<String, Int>?>(null) }
    if (opened != null && opened?.first != contentKey && document.blocks.isNotEmpty()) SideEffect { opened = null }
    val open = { note: Int -> opened = contentKey to note }
    val notes = rememberNoteControl(state, labels.notes.names(), if (note != null) open else null)
    val currentOnTableTap by rememberUpdatedState(onTableTap)
    val tables =
        if (onTableTap == null) {
            null
        } else {
            remember(state) { TableTaps(state) { currentOnTableTap?.invoke(it) } }
        }
    val look =
        TextLook(
            colors,
            obscuredEdges,
            drawBehindText,
            labels.content.names(),
            image,
            imageHasControls,
            control,
            notes,
            tables
        )
    if (selection != null) {
        LaunchedEffect(selection) { selection.forgetRequests() }
        SideEffect { selection.moveTo(document) }
    }
    LaidOutText(
        document = document,
        font = font,
        state = state,
        style = style,
        framePolicy = framePolicy,
        contentInsets = contentInsets,
        modifier = modifier
    ) { insets ->
        val presses =
            if (control != null) Modifier.selectsText(control) else Modifier.detectsLongPresses(state, onTextLongPress)
        if (control != null) ClearsSelectionOnBack(control)
        Box(Modifier.fillMaxSize().background(colors.background).then(presses)) {
            val text = state.textOf(document)
            val error = state.failure
            when {
                error != null -> failure(FailureContent(error, state::retry))

                text == null -> loading()

                else ->
                    Box(Modifier.takesFocusOnceFor(text)) {
                        when (text) {
                            is PagedText ->
                                ReaderPages(
                                    state,
                                    text,
                                    look,
                                    insets,
                                    tapZones,
                                    labels.pager,
                                    onCenterTap,
                                    pageOverlay,
                                    end
                                )

                            is ScrolledText ->
                                ReaderScroll(state, text, look, insets, labels.pager, onCenterTap, end)
                        }
                    }
            }
        }
        // The menu is beside the text and not in it, so that the gestures of the text do not take its touches.
        control?.openMenu?.let { Box(Modifier.fillMaxSize()) { selectionMenu(it) } }
        val index = opened?.takeIf { it.first == contentKey }?.second
        if (note != null && index != null) {
            val close = {
                opened = null
                notes.onClosed()
            }
            if (LocalOnBackPressedDispatcherOwner.current != null) BackHandler(onBack = close)
            Box(Modifier.fillMaxSize()) { note(NoteContent(index, close)) }
        }
    }
}

/** Lets the back gesture end the selection of [control] before it does anything else. */
@Composable
internal fun ClearsSelectionOnBack(control: SelectionControl) {
    // A handler that enters the composition later comes first.
    if (control.isTextSelected && LocalOnBackPressedDispatcherOwner.current != null) {
        BackHandler { control.selection.clear() }
    }
}

/**
 * Shows [text] with one paragraph for each line, and lets the user read through it.
 *
 * It fills the space that it is given. Another [text] starts at its beginning.
 *
 * @param text the lines, which end at `\r\n`, `\n`, or `\r`.
 * @param font the font of the text, or a [FontSet] of several fonts.
 * @param modifier applied to the whole reader.
 * @param style the direction, the size, and the distances of the text. The default is [ReaderStyle.Default].
 * @param colors the colors of the text and the page. The default is [ReaderDefaults.colors].
 */
@Composable
public fun DocumentReader(
    text: String,
    font: FontSpec,
    modifier: Modifier = Modifier,
    style: ReaderStyle = ReaderStyle.Default,
    colors: ReaderColors = ReaderDefaults.colors()
) {
    DocumentReader(remember(text) { Document.fromPlainText(text) }, font, modifier, style = style, colors = colors)
}
