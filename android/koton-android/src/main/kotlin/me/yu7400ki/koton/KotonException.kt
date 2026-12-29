package me.yu7400ki.koton

import me.yu7400ki.koton.ffi.FfiException
import me.yu7400ki.koton.ffi.InternalException

class KotonException(val reason: Reason, message: String? = null, cause: Throwable? = null) :
    Exception(message, cause) {
    enum class Reason {
        /** The source could not be opened. The cause is the exception of the source. */
        FontNotFound,

        /** The data is not a font. */
        FontUnreadable,

        /** The font lacks a table that the layout needs. */
        FontUnsupported,

        /** A length is not a finite positive number, a count is less than 1, or the value of a font axis is not finite. */
        InvalidOptions,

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
    val (reason, detail) =
        when (e) {
            is FfiException.FontUnreadable -> KotonException.Reason.FontUnreadable to e.detail
            is FfiException.FontUnsupported -> KotonException.Reason.FontUnsupported to e.detail
            is FfiException.InvalidOptions -> KotonException.Reason.InvalidOptions to e.detail
            is FfiException.TooLarge -> KotonException.Reason.TooLarge to "The text is too large."
        }
    throw KotonException(reason, detail, e)
} catch (e: InternalException) {
    throw KotonException(KotonException.Reason.Internal, e.message, e)
}
