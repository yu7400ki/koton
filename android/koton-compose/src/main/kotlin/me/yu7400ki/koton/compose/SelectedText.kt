package me.yu7400ki.koton.compose

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.TransactionTooLargeException
import androidx.compose.runtime.Stable
import androidx.compose.ui.geometry.Rect
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition

/** The selected characters that a menu is shown for. */
@Stable
public class SelectedText internal constructor(
    /** The positions of the selected characters. */
    public val range: PositionRange,
    private val document: Document,
    internal val control: SelectionControl
) {
    /** The characters without ruby and the marks of notes. `\n` stands between two paragraphs. */
    public val text: String by lazy(LazyThreadSafetyMode.NONE) { document.text(range) }

    /** The smallest rectangle on the reader around the selected characters that are shown. */
    public val bounds: Rect
        get() = control.boundsOf(range) ?: Rect.Zero

    /** The body, or the note that [range] is in. */
    private val whole: PositionRange
        get() = document.wholeOf(range.start.note)

    internal val isWhole: Boolean get() = range == whole

    /**
     * Puts [text] on the clipboard and ends the selection. If [text] is too long for the clipboard, it stays selected
     * and the user sees [ReaderSelectionLabels.copyFailed].
     */
    public fun copy() {
        if (control.putOnClipboard(text)) clear()
    }

    /** Selects all characters of the body, or of the note that [range] is in. */
    public fun selectAll() {
        control.selectAll(whole)
    }

    /** Ends the selection. */
    public fun clear() {
        control.selection.clear()
    }
}

/** Returns the range of the body or of [note]. */
internal fun Document.wholeOf(note: Int?) =
    PositionRange(nearest(TextPosition(0, 0, note)), nearest(TextPosition(Int.MAX_VALUE, 0, note)))

/** Returns the range of the paragraph that [position] is in, or null when it is in no paragraph. */
internal fun Document.paragraphOf(position: TextPosition): PositionRange? {
    val length = (blockAt(position) as? Block.Paragraph ?: return null).text.length
    return position.run { PositionRange(TextPosition(block, 0, note), TextPosition(block, length, note)) }
}

/** Puts [text] on the clipboard, and returns false when it is too long for that. */
internal fun Context.copyText(text: String): Boolean = try {
    getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("", text))
    true
} catch (e: RuntimeException) {
    if (e.cause !is TransactionTooLargeException) throw e
    false
}
