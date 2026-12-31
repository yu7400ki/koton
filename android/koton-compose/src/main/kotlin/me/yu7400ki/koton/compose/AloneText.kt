package me.yu7400ki.koton.compose

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isAltPressed
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.constrainHeight
import androidx.compose.ui.unit.dp
import kotlin.math.ceil
import kotlin.math.floor
import kotlinx.coroutines.launch
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.FontSpec
import me.yu7400ki.koton.KotonException
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.pager.ReaderPagerLabels

/**
 * Shows [alone] of [document] in horizontal lines, which are as long as the space, or as the columns of a table. It
 * scrolls when it is larger than its space. It shows the row of [position] first, and that of another [position] when it
 * changes.
 *
 * It fills the width that it is given, and is as high as its text.
 */
@Composable
internal fun AloneText(
    document: Document,
    alone: Alone,
    position: TextPosition,
    font: FontSpec,
    modifier: Modifier,
    selection: ReaderSelection?,
    style: ReaderStyle,
    colors: ReaderColors,
    noteLabels: ReaderNoteLabels,
    selectionLabels: ReaderSelectionLabels,
    onNoteMarkTap: ((note: Int) -> Unit)?,
    image: @Composable (Block.Image) -> Unit,
    selectionMenu: @Composable (SelectedText) -> Unit,
    failure: @Composable (KotonException, retry: () -> Unit) -> Unit
) {
    val state = rememberDocumentReaderState(document.contentKey, document.rowStart(position))
    val across = if (alone is Alone.Block) rememberScrollState() else null
    var shown by rememberSaveable(document.contentKey) { mutableStateOf(position.toSaved()) }
    if (shown != position.toSaved()) {
        SideEffect {
            shown = position.toSaved()
            state.requestScrollTo(document.rowStart(position))
            across?.run { dispatchRawDelta(-value.toFloat()) }
        }
    }
    val control =
        selection?.let { rememberSelectionControl(state, it, selectionLabels.names(), across) { ObscuredEdges.None } }
    if (selection != null) {
        SideEffect {
            selection.moveTo(document)
            // What was selected in another part ends with it.
            selection.range?.let { if (it !in alone) selection.clear() }
        }
        LaunchedEffect(selection) { selection.forgetRequests() }
    }
    val height by remember(state) { derivedStateOf { heightOf(state) } }
    val columns = remember(state, alone) { across?.let(::SpokenColumns) }
    val look =
        TextLook(
            colors = colors,
            image = image,
            selection = control,
            notes = rememberNoteControl(state, noteLabels.names(), onNoteMarkTap),
            columns = columns
        )
    val scrolls =
        if (across != null && columns != null) {
            Modifier.scrollsToSpokenCells(state, across, columns).scrollsAcross(across, state)
        } else {
            Modifier
        }
    LaidOutText(
        document = document,
        font = font,
        state = state,
        style = style.copy(mode = ReaderMode.HorizontalScroll),
        framePolicy = AloneFramePolicy,
        contentInsets = WindowInsets(0),
        modifier = modifier.asHighAs(height).then(scrolls),
        alone = alone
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

/** Returns the start of the row of the table that has [position], or [position] in a block without rows. */
private fun Document.rowStart(position: TextPosition): TextPosition {
    val nearest = nearest(position)
    val table = blockAt(nearest) as? Block.Table ?: return nearest
    val row = table.cellAt(nearest.offset)?.row ?: 0
    return TextPosition(nearest.block, table.cell(row, 0)?.start ?: 0, nearest.note)
}

/** Lines as long as the space. The annotations of the first one are at its top. */
private object AloneFramePolicy : ReaderFramePolicy by ReaderFramePolicy.Default {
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
        "The text needs a limit of its width and its height. A parent that scrolls gives it none in its direction."
    }
    val size = Constraints.fixed(constraints.maxWidth, constraints.constrainHeight(height ?: constraints.maxHeight))
    val placeable = measurable.measure(size)
    layout(placeable.width, placeable.height) { placeable.place(0, 0) }
}

/** The distance that an arrow key scrolls across the text. */
private val arrowKeyDistance = 120.dp

/** Makes the text of [state] as wide as its table, and scrolls it with [scroll] and with the arrows at its sides. */
@Composable
private fun Modifier.scrollsAcross(scroll: ScrollState, state: DocumentReaderState): Modifier {
    val scope = rememberCoroutineScope()
    val distance = with(LocalDensity.current) { arrowKeyDistance.toPx() }
    return onKeyEvent { event ->
        val hasModifier = event.run { isShiftPressed || isCtrlPressed || isAltPressed || isMetaPressed }
        val step =
            when (event.key) {
                Key.DirectionLeft -> -distance
                Key.DirectionRight -> distance
                else -> 0f
            }
        val canScroll = if (step < 0) scroll.canScrollBackward else step > 0 && scroll.canScrollForward
        if (canScroll && !hasModifier && event.type == KeyEventType.KeyDown) {
            scope.launch { scroll.animateScrollBy(step) }
        }
        canScroll && !hasModifier
    }.horizontalScroll(scroll).layout { measurable, constraints ->
        val width = maxOf(constraints.minWidth, state.layout?.tableWidth ?: 0)
        val placeable = measurable.measure(Constraints.fixed(width, constraints.maxHeight))
        layout(placeable.width, placeable.height) { placeable.place(0, 0) }
    }
}

/** The width of the table that this layout has alone, with a space at both sides, or null for another block. */
private val DocumentLayout.tableWidth: Int?
    get() {
        val table = lines.firstOrNull()?.let { document.blockAt(it.range.start) } as? Block.Table ?: return null
        // The table is in the middle. The widest text of a column is as wide as the column without its spaces.
        val middle = pageWidth / 2
        val half = lines.maxOf { maxOf(middle - it.rect.left, it.rect.right - middle) }
        return ceil(2 * half + metrics.fontSize * (table.scale + 1)).toInt()
    }
