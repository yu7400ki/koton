package me.yu7400ki.koton.compose

import android.icu.text.BreakIterator
import android.icu.util.ULocale
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition

/**
 * Remembers a selection that is restored with the activity. One reader, note, or table at a time
 * can use it.
 */
@Composable
public fun rememberReaderSelection(): ReaderSelection =
    rememberSaveable(saver = ReaderSelection.Saver) { ReaderSelection() }

/**
 * The part of a text that the user selects. It stays the same when the page or the layout changes. A document with
 * another content ends it.
 */
@Stable
public class ReaderSelection {
    /** The document that [range] is in, or null before a reader shows one. */
    private var document: Document? = null

    /** The [Document.contentKey] of the document that [range] is in, or null while [range] can be in any. */
    private var contentKey: String? = null

    /** The range that the app last selected, as it was before [document] corrected it, for a short time. */
    private var requested: PositionRange? by mutableStateOf(null)

    /** The selected characters, or null while nothing is selected. */
    public var range: PositionRange? by mutableStateOf(null)
        private set

    /** The characters of [range], or null while nothing is selected or no reader shows the document. */
    internal val text: String?
        get() = range?.let { document?.textForCopy(it) }

    /**
     * Selects the characters of [range]. An empty [range] ends the selection. Before a reader shows a document, the
     * request waits for it. Together with another document for the reader, it is a range in that document.
     */
    public fun select(range: PositionRange) {
        requested = range.takeUnless { it.isEmpty }
        show(range)
    }

    /** Selects the characters of [range], which is in the document on the reader. */
    internal fun selectByUser(range: PositionRange) {
        requested = null
        show(range)
    }

    /** Ends the selection. */
    public fun clear() {
        requested = null
        range = null
    }

    private fun show(range: PositionRange?) {
        val inDocument = document?.let { range?.within(it) } ?: range
        this.range = inDocument?.takeUnless { it.isEmpty }
    }

    /** Follows a change of the document on the reader. */
    internal fun moveTo(document: Document) {
        // A document without blocks stands for a text that is not there yet, which can have the selected characters.
        if (document === this.document || document.blocks.isEmpty()) return
        val hasSameContent = contentKey == null || contentKey == document.contentKey
        this.document = document
        contentKey = document.contentKey
        show(requested ?: range.takeIf { hasSameContent })
    }

    /** Forgets each request of the app when a document can no longer come together with it, until it is cancelled. */
    internal suspend fun forgetRequests() {
        forgetAfterNextFrame({ requested }) { requested = null }
    }

    /** Functions that make a [ReaderSelection]. */
    public companion object {
        /** Saves the range of a [ReaderSelection] and the content that it is in. */
        public val Saver: Saver<ReaderSelection, Any> = listSaver(
            save = { selection ->
                selection.range?.run { listOf(selection.contentKey, start.toSaved(), end.toSaved()) }.orEmpty()
            },
            restore = { saved ->
                ReaderSelection().apply {
                    if (saved.isNotEmpty()) {
                        val (key, start, end) = saved
                        contentKey = key as String?
                        range = PositionRange(positionOf(start), positionOf(end))
                    }
                }
            }
        )
    }
}

private fun PositionRange.within(document: Document) = PositionRange(document.nearest(start), document.nearest(end))

/**
 * Returns the word that [character] of a paragraph or a cell is in, or [character] when it is a space or a punctuation
 * mark.
 */
internal fun Document.wordOf(character: PositionRange): PositionRange {
    val start = character.start
    val part = checkNotNull(partAt(start))
    val partStart = part.range.start.offset
    val words = BreakIterator.getWordInstance(ULocale.JAPANESE)
    words.setText(part.paragraph.text)
    val end = words.following(start.offset - partStart)
    if (words.ruleStatus < BreakIterator.WORD_NONE_LIMIT) return character
    return PositionRange(
        TextPosition(start.block, partStart + words.previous(), start.note),
        TextPosition(start.block, maxOf(partStart + end, character.end.offset), start.note)
    )
}
