package me.yu7400ki.koton.compose

import androidx.compose.runtime.Stable
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.KotonException

/** What a reader gives to the content that shows a note. Later versions can give more. */
@Stable
public sealed interface NoteScope {
    /** The index of the note in [Document.notes]. */
    public val note: Int

    /** Closes the note, as the back gesture does. */
    public fun close()
}

/** What a reader gives to the content that shows a failure. Later versions can give more. */
@Stable
public sealed interface FailureScope {
    /** The reason why there is no text. */
    public val error: KotonException

    /** Loads the font and lays the text out again. */
    public fun retry()
}

/** What a reader gives to the content that shows an image. Later versions can give more. */
@Stable
public sealed interface ImageScope {
    /** The image to show. */
    public val image: Block.Image
}

internal data class NoteContent(override val note: Int, private val onClose: () -> Unit) : NoteScope {
    override fun close() = onClose()
}

internal data class FailureContent(override val error: KotonException, private val onRetry: () -> Unit) :
    FailureScope {
    override fun retry() = onRetry()
}

internal data class ImageContent(override val image: Block.Image) : ImageScope
