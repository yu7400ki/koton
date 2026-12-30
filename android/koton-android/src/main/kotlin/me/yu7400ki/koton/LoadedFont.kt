package me.yu7400ki.koton

import android.content.res.Resources
import android.graphics.fonts.Font
import androidx.annotation.WorkerThread
import java.io.IOException
import me.yu7400ki.koton.ffi.FfiFont
import me.yu7400ki.koton.ffi.FfiLayout
import me.yu7400ki.koton.ffi.FfiSubstitution
import me.yu7400ki.koton.ffi.FfiVariation

/** A font to lay text out with and to draw it. */
class LoadedFont private constructor(val androidFont: Font, private val native: FfiFont) {
    /** What the layout does in place of the glyphs and values that the font lacks. */
    val substitutions: Set<FontSubstitution> = native.substitutions().mapTo(mutableSetOf()) { it.toPublic() }

    internal val ink = GlyphInk(androidFont)

    @Throws(KotonException::class)
    fun metrics(options: LayoutOptions): LayoutMetrics = callNative { native.metrics(options.toFfi()) }.toPublic()

    @WorkerThread
    @Throws(KotonException::class)
    fun layOut(document: Document, options: LayoutOptions, frame: LayoutFrame): DocumentLayout = callNative {
        val layout = FfiLayout(native, document.toFfi(), options.toFfi(), frame.toFfi())
        DocumentLayout(document, this, options, frame, layout)
    }

    companion object {
        @WorkerThread
        @Throws(KotonException::class)
        fun load(source: FontSource): LoadedFont {
            if (!Koton.isAvailable) {
                throw KotonException(
                    KotonException.Reason.NativeLibraryMissing,
                    "The native library of koton cannot be loaded."
                )
            }
            val font =
                try {
                    source.open()
                } catch (e: IOException) {
                    throw notFound(source, e)
                } catch (e: Resources.NotFoundException) {
                    throw notFound(source, e)
                }
            if (font.ttcIndex < 0) {
                throw KotonException(
                    KotonException.Reason.FontUnreadable,
                    "The data has no font at index ${font.ttcIndex}."
                )
            }
            // Another user of the font can have moved the position of its buffer.
            val data = font.buffer.duplicate().apply { clear() }
            val variations = font.axes.orEmpty().map { FfiVariation(it.tag, it.styleValue) }
            return callNative { LoadedFont(font, FfiFont(data, font.ttcIndex.toUInt(), variations)) }
        }

        private fun notFound(source: FontSource, cause: Exception) =
            KotonException(KotonException.Reason.FontNotFound, "$source cannot be opened.", cause)
    }
}

enum class FontSubstitution {
    EmphasisMark,
    Dash,
    LongDash,
    VerticalForms,
    VerticalMetrics,
    LineMetrics,
    UprightGroups,
    PunctuationWidth
}

internal fun FfiSubstitution.toPublic(): FontSubstitution = when (this) {
    FfiSubstitution.EMPHASIS_MARK -> FontSubstitution.EmphasisMark
    FfiSubstitution.DASH -> FontSubstitution.Dash
    FfiSubstitution.LONG_DASH -> FontSubstitution.LongDash
    FfiSubstitution.VERTICAL_FORMS -> FontSubstitution.VerticalForms
    FfiSubstitution.VERTICAL_METRICS -> FontSubstitution.VerticalMetrics
    FfiSubstitution.LINE_METRICS -> FontSubstitution.LineMetrics
    FfiSubstitution.UPRIGHT_GROUPS -> FontSubstitution.UprightGroups
    FfiSubstitution.PUNCTUATION_WIDTH -> FontSubstitution.PunctuationWidth
}
