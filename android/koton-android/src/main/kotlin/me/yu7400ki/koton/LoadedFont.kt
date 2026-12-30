package me.yu7400ki.koton

import android.content.res.Resources
import android.graphics.fonts.Font
import androidx.annotation.WorkerThread
import java.io.IOException
import me.yu7400ki.koton.ffi.FfiFont
import me.yu7400ki.koton.ffi.FfiFonts
import me.yu7400ki.koton.ffi.FfiLayout
import me.yu7400ki.koton.ffi.FfiNamedFonts
import me.yu7400ki.koton.ffi.FfiSubstitution
import me.yu7400ki.koton.ffi.FfiVariation

/** Fonts to lay text out with and to draw it. */
class LoadedFont private constructor(
    /**
     * All fonts. They are the body, the Latin font, the fallbacks, and those with a name, in the order in which they were
     * given.
     */
    val faces: List<FontFace>,
    private val native: FfiFonts
) {
    @Throws(KotonException::class)
    fun metrics(options: LayoutOptions): LayoutMetrics = callNative { native.metrics(options.toFfi()) }.toPublic()

    @WorkerThread
    @Throws(KotonException::class)
    fun layOut(document: Document, options: LayoutOptions, frame: LayoutFrame): DocumentLayout = callNative {
        val layout = FfiLayout(document.toFfi(), native, options.toFfi(), frame.toFfi())
        DocumentLayout(document, this, options, frame, layout)
    }

    companion object {
        @WorkerThread
        @Throws(KotonException::class)
        fun load(font: FontSpec): LoadedFont {
            if (!Koton.isAvailable) {
                throw KotonException(
                    KotonException.Reason.NativeLibraryMissing,
                    "The native library of koton cannot be loaded."
                )
            }
            val loader = FontLoader()
            val fonts = loader.load(font)
            return LoadedFont(loader.faces.toList(), fonts)
        }
    }
}

/** Opens each source once. */
private class FontLoader {
    /** The fonts in the order of those of a layout, where a font stands once for each place that it has. */
    val faces = mutableListOf<FontFace>()
    private val opened = mutableMapOf<FontSource, FontFace>()

    fun load(font: FontSpec): FfiFonts = when (font) {
        is FontSet -> load(font, font.named)
        is FontSource -> load(FontSet(font), emptyMap())
        else -> error("$font has no fonts.")
    }

    private fun load(set: FontSet, named: Map<String, FontSpec>): FfiFonts {
        val body = open(set.body)
        val latin = set.latin?.let(::open)
        val fallbacks = set.fallbacks.map(::open)
        val sets =
            named.map { (name, font) ->
                // The names of a set with a name have no effect.
                val fonts = if (font is FontSet) load(font, emptyMap()) else load(font)
                FfiNamedFonts(name.replaceLoneSurrogates(), fonts)
            }
        return callNative { FfiFonts(body, latin, set.latinScale, fallbacks, sets) }
    }

    private fun open(source: FontSource): FfiFont {
        val face = opened.getOrPut(source) { FontFace.of(source) }
        faces += face
        return face.native
    }
}

/** One of the fonts of a [LoadedFont]. */
class FontFace private constructor(val androidFont: Font, internal val native: FfiFont) {
    /** What the layout does in place of the glyphs and values that the font lacks. */
    val substitutions: Set<FontSubstitution> = native.substitutions().mapTo(mutableSetOf()) { it.toPublic() }

    internal val ink = GlyphInk(androidFont)

    internal companion object {
        fun of(source: FontSource): FontFace {
            val font =
                try {
                    source.open()
                } catch (e: IOException) {
                    throw notFound(source, e)
                } catch (e: Resources.NotFoundException) {
                    throw notFound(source, e)
                } catch (e: SecurityException) {
                    throw notFound(source, e)
                }
            if (font.ttcIndex < 0) {
                throw KotonException(
                    KotonException.Reason.FontUnreadable,
                    "$source: The data has no font at index ${font.ttcIndex}."
                )
            }
            // Another user of the font can have moved the position of its buffer.
            val data = font.buffer.duplicate().apply { clear() }
            val variations = font.axes.orEmpty().map { FfiVariation(it.tag, it.styleValue) }
            return callNative(source) { FontFace(font, FfiFont(data, font.ttcIndex.toUInt(), variations)) }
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
