package me.yu7400ki.koton.compose

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.res.stringResource

/**
 * The names of the actions that screen readers offer on a paragraph or a cell of a table, and the message about a failed
 * copy. A null label is that of koton in the language of the device, which is Japanese or English. Devices in other
 * languages use the English one.
 *
 * Labels with the same values are equal.
 *
 * @param select the action that selects the paragraph. The default of null is "Select this paragraph".
 * @param extend the action that extends the selection to the whole paragraph. The default of null is
 * "Extend the selection to this paragraph".
 * @param copy the action that copies the selected text. The default of null is "Copy the selected text".
 * @param clear the action that ends the selection. The default of null is "Clear the selection".
 * @param copyFailed the message to the user when the selected text is too long for the clipboard. The default of null is
 * "The text is too long to be copied".
 */
@Immutable
public class ReaderSelectionLabels(
    /** The action that selects the paragraph. */
    public val select: String? = null,
    /** The action that extends the selection to the whole paragraph. */
    public val extend: String? = null,
    /** The action that copies the selected text. */
    public val copy: String? = null,
    /** The action that ends the selection. */
    public val clear: String? = null,
    /** The message to the user when the selected text is too long for the clipboard. */
    public val copyFailed: String? = null
) {
    private val values get() = listOf(select, extend, copy, clear, copyFailed)

    override fun equals(other: Any?): Boolean = other is ReaderSelectionLabels && values == other.values

    override fun hashCode(): Int = values.hashCode()

    override fun toString(): String = "ReaderSelectionLabels(select=$select, extend=$extend, copy=$copy, " +
        "clear=$clear, copyFailed=$copyFailed)"

    public companion object {
        /** The labels of koton in the language of the device. */
        public val Default: ReaderSelectionLabels = ReaderSelectionLabels()
    }
}

/** What a reader says about a selection, in the language of the reader. */
internal data class SelectionNames(
    val select: String,
    val extend: String,
    val copy: String,
    val clear: String,
    val copyFailed: String
)

@Composable
internal fun ReaderSelectionLabels.names(): SelectionNames = SelectionNames(
    select = select ?: stringResource(R.string.koton_compose_select_paragraph),
    extend = extend ?: stringResource(R.string.koton_compose_extend_selection),
    copy = copy ?: stringResource(R.string.koton_compose_copy_selection),
    clear = clear ?: stringResource(R.string.koton_compose_clear_selection),
    copyFailed = copyFailed ?: stringResource(R.string.koton_compose_copy_failed)
)
