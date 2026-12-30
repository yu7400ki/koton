package me.yu7400ki.koton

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
         * A length of the options or the frame is not a finite positive number, a count is less than 1, or the value of a
         * font axis is not finite.
         */
        InvalidOption,

        /**
         * A length or a scale in the document is not finite, is negative, or is 0 where it has to be positive, or a count
         * or a level is not in its range.
         */
        InvalidDocument,

        /** The text has more characters or lines than a layout can hold. */
        TooLarge,

        /** The native library cannot be loaded. */
        NativeLibraryMissing,

        /** A defect of koton. */
        Internal
    }
}

/** Runs [block], which calls the native library, and turns its exceptions into those of the public API. */
internal inline fun <T> callNative(block: () -> T): T = try {
    block()
} catch (e: FfiException) {
    throw e.toPublic()
} catch (e: InternalException) {
    throw KotonException(KotonException.Reason.Internal, e.message, e)
}

internal fun FfiException.toPublic(): KotonException = when (this) {
    is FfiException.FontUnreadable -> KotonException(KotonException.Reason.FontUnreadable, detail, this)
    is FfiException.FontUnsupported -> KotonException(KotonException.Reason.FontUnsupported, detail, this)
    is FfiException.InvalidOption -> KotonException(KotonException.Reason.InvalidOption, detail, this)
    is FfiException.InvalidDocument -> invalidDocument(detail, position.toPublic(), this)
    is FfiException.TooLarge -> KotonException(KotonException.Reason.TooLarge, "The text is too large.", this)
}

internal fun invalidDocument(detail: String, position: TextPosition, cause: Throwable? = null) =
    KotonException(KotonException.Reason.InvalidDocument, "$detail at $position.", cause, position)
