package me.yu7400ki.koton.compose

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.res.stringResource

/**
 * The message about a failed copy. A null label is that of koton in the language of the device, which is Japanese or
 * English. Devices in other languages use the English one.
 *
 * Labels with the same values are equal.
 *
 * @param copyFailed the message to the user when the selected text is too long for the clipboard.
 */
@Immutable
public class ReaderSelectionLabels(
    /** The message to the user when the selected text is too long for the clipboard. */
    public val copyFailed: String? = null
) {
    override fun equals(other: Any?): Boolean = other is ReaderSelectionLabels && copyFailed == other.copyFailed

    override fun hashCode(): Int = copyFailed.hashCode()

    override fun toString(): String = "ReaderSelectionLabels(copyFailed=$copyFailed)"

    public companion object {
        /** The labels of koton in the language of the device. */
        public val Default: ReaderSelectionLabels = ReaderSelectionLabels()
    }
}

/** What a reader says about a selection, in the language of the reader. */
internal class SelectionNames(val copyFailed: String)

@Composable
internal fun ReaderSelectionLabels.names(): SelectionNames =
    SelectionNames(copyFailed = copyFailed ?: stringResource(R.string.koton_compose_copy_failed))
