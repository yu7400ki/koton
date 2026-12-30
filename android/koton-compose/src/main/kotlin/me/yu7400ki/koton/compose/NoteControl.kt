package me.yu7400ki.koton.compose

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.CustomAccessibilityAction
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.first
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.NoteMark
import me.yu7400ki.koton.PlacedNoteMark

/**
 * How long a part of the text is on the screen before a screen reader goes to it, and how long it is told to. The system
 * learns of the changes of the screen in intervals of 100 milliseconds.
 */
internal const val APPEARANCE_MILLIS = 300L
private const val FOCUS_MILLIS = 500L

/** Makes the [NoteControl] of the reader of [state]. [onOpen] shows a note. With null, nothing does. */
@Composable
internal fun rememberNoteControl(
    state: DocumentReaderState,
    names: NoteNames,
    onOpen: ((note: Int) -> Unit)?
): NoteControl {
    val currentOnOpen by rememberUpdatedState(onOpen)
    val opens = onOpen != null
    val control =
        remember(state, names, opens) {
            NoteControl(state, names, if (opens) ({ currentOnOpen?.invoke(it) }) else null)
        }
    LaunchedEffect(control) { control.leadScreenReaders() }
    return control
}

/** What a user does with the marks of notes in the text of [state]. [open] shows a note, or is null when nothing does. */
@Stable
internal class NoteControl(
    private val state: DocumentReaderState,
    val names: NoteNames,
    private val open: ((note: Int) -> Unit)?
) {
    /** A paragraph of the body or of [note] with a mark. */
    private data class MarkPlace(val note: Int?, val block: Int, val mark: NoteMark)

    /** The paragraph that a screen reader goes to next. */
    private var target: MarkPlace? by mutableStateOf(null)

    /** The [target] while the screen reader is told to go there. */
    private var focused: MarkPlace? by mutableStateOf(null)

    /** The paragraph from which a screen reader opened the note that is shown. */
    private var opener: MarkPlace? = null

    /** Takes a tap at [point] on a mark, and shows its note. Returns false away from the marks of notes. */
    fun takesTap(point: Offset): Boolean {
        val open = open ?: return false
        if (state.isMoving) return false
        val note = state.hitTest(point)?.noteOfMark ?: return false
        if (state.layout?.document?.hasNote(note) != true) return false
        opener = null
        open(note)
        return true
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
                    opener = part.range?.start?.run { MarkPlace(note, block, mark) }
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
        target = MarkPlace(placed.position.note, placed.position.block, placed.mark)
    }

    /** Returns whether a screen reader has to go to [part] now. */
    fun leadsTo(part: SpokenPart): Boolean {
        val focused = focused ?: return false
        val start = part.range?.start ?: return false
        return start.note == focused.note && start.block == focused.block && focused.mark in part.marks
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
