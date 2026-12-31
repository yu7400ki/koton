package me.yu7400ki.koton.compose

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.TransactionTooLargeException
import androidx.compose.runtime.Stable
import androidx.compose.ui.geometry.Rect
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.DocumentLayout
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
    /** The characters in the form of [Document.textForCopy]. */
    public val text: String by lazy(LazyThreadSafetyMode.NONE) { document.textForCopy(range) }

    /** The smallest rectangle on the reader around the selected characters that are shown. */
    public val bounds: Rect
        get() = control.boundsOf(range) ?: Rect.Zero

    /** The body, the note that [range] is in, or the table that is shown alone. */
    private val whole: PositionRange
        get() = control.wholeOf(range.start.note) ?: document.wholeOf(range.start.note)

    internal val isWhole: Boolean get() = range == whole

    /**
     * Puts [text] on the clipboard and ends the selection. If [text] is too long for the clipboard, it stays selected
     * and the user sees [ReaderSelectionLabels.copyFailed].
     */
    public fun copy() {
        if (control.putOnClipboard(text)) clear()
    }

    /**
     * Selects all characters of the body, or of the note that [range] is in. In a [DocumentTable], it selects those of
     * the table that is shown.
     */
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

/** Returns the text of the body or of [note], or only that of the block that is laid out alone. */
internal fun DocumentLayout.wholeOf(note: Int?): PositionRange =
    rangeOf(lines.indices)?.takeIf { it.start.note == note } ?: document.wholeOf(note)

/** Puts [text] on the clipboard, and returns false when it is too long for that. */
internal fun Context.copyText(text: String): Boolean = try {
    getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("", text))
    true
} catch (e: RuntimeException) {
    if (e.cause !is TransactionTooLargeException) throw e
    false
}
