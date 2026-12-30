package me.yu7400ki.koton.compose

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.first
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.PlacedNoteMark
import me.yu7400ki.koton.TextPosition

/**
 * How long a part of the text is on the screen before a screen reader goes to it, and how long it is told to. The system
 * learns of the changes of the screen in intervals of 100 milliseconds.
 */
internal const val APPEARANCE_MILLIS = 300L
private const val FOCUS_MILLIS = 500L

/** The side of the square around the middle of a mark that takes taps at least. */
private val markTouchSize = 48.dp

/** Makes the [NoteControl] of the reader of [state]. [onOpen] shows a note. With null, nothing does. */
@Composable
internal fun rememberNoteControl(
    state: DocumentReaderState,
    names: NoteNames,
    onOpen: ((note: Int) -> Unit)?
): NoteControl {
    val currentOnOpen by rememberUpdatedState(onOpen)
    val opens = onOpen != null
    val reach = with(LocalDensity.current) { markTouchSize.toPx() / 2 }
    val opener = rememberSaveable(state, stateSaver = OpenerSaver) { mutableStateOf(null) }
    val control =
        remember(state, names, opens, reach, opener) {
            NoteControl(state, names, reach, opener, if (opens) ({ currentOnOpen?.invoke(it) }) else null)
        }
    LaunchedEffect(control) { control.leadScreenReaders() }
    return control
}

private val OpenerSaver =
    Saver<TextPosition?, List<Int?>>(save = { it?.toSaved().orEmpty() }, restore = {
        if (it.isEmpty()) null else positionOf(it)
    })

/**
 * What a user does with the marks of notes in the text of [state]. [open] shows a note, or is null when nothing does. A
 * tap is for a mark as far as [reach] from its middle. [opener] is the place of the mark from whose paragraph a screen
 * reader opened the note that is shown.
 */
@Stable
internal class NoteControl(
    private val state: DocumentReaderState,
    val names: NoteNames,
    private val reach: Float,
    opener: MutableState<TextPosition?>,
    private val open: ((note: Int) -> Unit)?
) {
    private var opener by opener

    /** The place of the mark to whose paragraph a screen reader goes next. */
    private var target: TextPosition? by mutableStateOf(null)

    /** The [target] while the screen reader is told to go there. */
    private var focused: TextPosition? by mutableStateOf(null)

    /** Takes a tap at [point] on or near a mark, and shows its note. Returns false away from the marks of notes. */
    fun takesTap(point: Offset): Boolean {
        val open = open ?: return false
        if (state.isMoving) return false
        val document = state.layout?.document ?: return false
        val note = state.hitTest(point)?.noteOfMark ?: noteNear(point)
        if (note == null || !document.hasNote(note)) return false
        open(note)
        return true
    }

    /** Returns the note of the mark with the nearest middle of those in reach of [point], or null without one. */
    private fun noteNear(point: Offset): Int? {
        val text = state.shownText?.visibleText() ?: return null
        val marks = text.layout.noteMarks.filter { it.line in text.lines && text.layout.document.hasNote(it.mark.note) }
        return marks.map { it.mark.note to it.rect.toRect().translate(text.origin) }
            .filter { (_, rect) ->
                abs(point.x - rect.center.x) <= maxOf(reach, rect.width / 2) &&
                    abs(point.y - rect.center.y) <= maxOf(reach, rect.height / 2)
            }.minByOrNull { (_, rect) -> (point - rect.center).getDistanceSquared() }?.first
    }

    /** Returns to the paragraph from which a screen reader opened the note, which is not shown any more. */
    fun onClosed() {
        target = opener ?: return
        opener = null
    }

    /** Returns what a screen reader can do with [part]. */
    fun actionsOf(part: SpokenPart): List<CustomAccessibilityAction> = buildList {
        val open = open
        if (open != null) {
            for (mark in part.marks) {
                if (state.layout?.document?.hasNote(mark.note) != true) continue
                val action = CustomAccessibilityAction(names.openNote.withMark(mark.text)) {
                    opener = part.range?.start?.run { TextPosition(block, mark.offset, note) }
                    open(mark.note)
                    true
                }
                add(action)
            }
        }
        part.markOfNote?.let { placed ->
            val action = CustomAccessibilityAction(names.backToNoteMark.withMark(placed.mark.text)) {
                goTo(placed)
                true
            }
            add(action)
        }
    }

    private fun goTo(placed: PlacedNoteMark) {
        val line = state.layout?.lines?.getOrNull(placed.line) ?: return
        val isShown =
            when (val text = state.shownText) {
                is ScrolledText -> placed.line in text.readableLines()
                else -> line.page == state.shownPage
            }
        if (!isShown) state.requestScrollTo(line.range.start)
        target = placed.position
    }

    /** Returns whether a screen reader has to go to [part] now. */
    fun leadsTo(part: SpokenPart): Boolean {
        val focused = focused ?: return false
        val start = part.range?.start ?: return false
        val isInParagraph = start.note == focused.note && start.block == focused.block
        return isInParagraph && part.marks.any { it.offset == focused.offset }
    }

    /** Leads screen readers to the paragraphs that they go back to, until it is cancelled. */
    suspend fun leadScreenReaders() {
        snapshotFlow { target }.collectLatest { target ->
            focused = null
            if (target == null) return@collectLatest
            snapshotFlow { state.isMoving }.first { !it }
            // A screen reader hears only of a change of a part that it knows.
            delay(APPEARANCE_MILLIS)
            focused = target
            delay(FOCUS_MILLIS)
            this.target = null
        }
    }
}

private fun Document.hasNote(note: Int): Boolean = note in notes.indices
