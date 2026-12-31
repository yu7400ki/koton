package me.yu7400ki.koton

import java.lang.ref.Reference
import me.yu7400ki.koton.ffi.FfiException
import me.yu7400ki.koton.ffi.InternalException

/** @param position where the document has the value that is not valid, or null when the failure is not one of the document. */
class KotonException(
    val reason: Reason,
    message: String? = null,
    cause: Throwable? = null,
    val position: TextPosition? = null
) : Exception(message, cause) {
    enum class Reason {
        /** The source could not be opened. The cause is the exception of the source. */
        FontNotFound,

        /** The data is not a font. */
        FontUnreadable,

        /** The font lacks a table that the layout needs. */
        FontUnsupported,

        /**
         * A length or a scale of the options, the frame, or the fonts is not a finite positive number, the scale of a Latin
         * font makes its characters too large for finite positions, the line height is less than the font size, a count is
         * less than 1, the value of a font axis is not finite, or fonts have the name [FontSet.Unnamed].
         */
        InvalidOption,

        /**
         * A length or a scale in the document is not finite, is negative, or is 0 where it has to be positive, or a count,
         * a level, or the index of a note is not in its range.
         */
        InvalidDocument,

        /** The document names a font that the fonts do not have. */
        UnknownFontName,

        /** The text has more characters or lines than a layout can hold. */
        TooLarge,

        /** The native library cannot be loaded. */
        NativeLibraryMissing,

        /** A defect of koton. */
        Internal
    }
}

/**
 * Runs [block], which calls the native library, and turns its exceptions into those of the public API.
 *
 * The native library reads the data of the fonts in the memory of the Android fonts. [holder] refers to all of those
 * that the call uses, and they stay there until it returns.
 *
 * @param source the font that is loaded, if any.
 */
internal inline fun <T> callNative(holder: Any, source: FontSource? = null, block: () -> T): T = try {
    block()
} catch (e: FfiException) {
    throw e.toPublic(source)
} catch (e: InternalException) {
    throw KotonException(KotonException.Reason.Internal, e.message, e)
} finally {
    Reference.reachabilityFence(holder)
}

/** @param source the font that is loaded, if any. */
internal fun FfiException.toPublic(source: FontSource? = null): KotonException = when (this) {
    is FfiException.FontUnreadable -> KotonException(
        KotonException.Reason.FontUnreadable,
        describe(source, detail),
        this
    )

    is FfiException.FontUnsupported -> KotonException(
        KotonException.Reason.FontUnsupported,
        describe(source, detail),
        this
    )

    is FfiException.InvalidOption -> KotonException(KotonException.Reason.InvalidOption, describe(source, detail), this)

    is FfiException.InvalidDocument -> invalidDocument(detail, position.toPublic(), this)

    is FfiException.UnknownFontName -> {
        val place = position.toPublic()
        KotonException(KotonException.Reason.UnknownFontName, "$detail at $place.", this, place)
    }

    is FfiException.TooLarge -> KotonException(KotonException.Reason.TooLarge, "The text is too large.", this)
}

private fun describe(source: FontSource?, detail: String) = if (source == null) detail else "$source: $detail"

internal fun invalidDocument(detail: String, position: TextPosition, cause: Throwable? = null) =
    KotonException(KotonException.Reason.InvalidDocument, "$detail at $position.", cause, position)
