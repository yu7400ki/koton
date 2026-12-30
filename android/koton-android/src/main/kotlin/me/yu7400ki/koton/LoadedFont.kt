package me.yu7400ki.koton

import android.content.res.Resources
import android.graphics.fonts.Font
import androidx.annotation.WorkerThread
import java.io.IOException
import java.lang.ref.WeakReference
import java.util.WeakHashMap
import me.yu7400ki.koton.ffi.FfiFont
import me.yu7400ki.koton.ffi.FfiFonts
import me.yu7400ki.koton.ffi.FfiLayout
import me.yu7400ki.koton.ffi.FfiNamedFonts
import me.yu7400ki.koton.ffi.FfiPart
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
    fun metrics(options: LayoutOptions): LayoutMetrics = callNative(this) { native.metrics(options.toFfi()) }.toPublic()

    @WorkerThread
    @Throws(KotonException::class)
    fun layOut(document: Document, options: LayoutOptions, frame: LayoutFrame): DocumentLayout =
        layOut(document, FfiPart.Whole, null, options, frame)

    /**
     * Lays the note at [note] out alone in [frame], with the font size of [options] as the size of its text. A document
     * without the note gives a layout without lines.
     */
    @WorkerThread
    @Throws(KotonException::class)
    fun layOutNote(document: Document, note: Int, options: LayoutOptions, frame: LayoutFrame): DocumentLayout {
        val alone = PositionRange(TextPosition(0, 0, note), document.endOf(note))
        // A negative index becomes one beyond all notes.
        return layOut(document, FfiPart.Note(note.toUInt()), alone, options, frame)
    }

    /**
     * Lays the block that [position] is in out alone in [frame]. A position without a block gives a layout without lines.
     */
    @WorkerThread
    @Throws(KotonException::class)
    fun layOutBlock(
        document: Document,
        position: TextPosition,
        options: LayoutOptions,
        frame: LayoutFrame
    ): DocumentLayout {
        val start = document.resolve(position).run { TextPosition(block, 0, note) }
        val alone = PositionRange(start, document.resolve(TextPosition(start.block, Int.MAX_VALUE, start.note)))
        return layOut(document, FfiPart.Block(start.toFfi()), alone, options, frame)
    }

    /** Lays out [part], which has the text [alone] when it is not the whole document. */
    private fun layOut(
        document: Document,
        part: FfiPart,
        alone: PositionRange?,
        options: LayoutOptions,
        frame: LayoutFrame
    ) = callNative(this) {
        val converted = ConvertedDocument(document)
        val layout = FfiLayout(converted.native, part, native, options.toFfi(), frame.toFfi())
        DocumentLayout(document, this, options, frame, alone, layout, converted.images)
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

private class FontLoader {
    /** The fonts in the order of those of a layout, where a font stands once for each place that it has. */
    val faces = mutableListOf<FontFace>()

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
        return callNative(faces) { FfiFonts(body, latin, set.latinScale, fallbacks, sets) }
    }

    private fun open(source: FontSource): FfiFont {
        val face = OpenFaces.of(source)
        faces += face
        return face.native
    }
}

/** The fonts that are in use anywhere in the process. Any thread can use it. */
private object OpenFaces {
    /** A face refers to the key of its entry, so that the entry exists for as long as the face. */
    private val faces = WeakHashMap<Any, WeakReference<FontFace>>()

    /** Returns the font of [source] that is in use, or opens it. */
    fun of(source: FontSource): FontFace = source.orNotFound { find() }.use { found ->
        inUse(found.key)?.let { return it }
        // The lock is not held here, so that one slow source does not hold up the others.
        val face = FontFace.of(source, found)
        synchronized(faces) {
            inUse(found.key) ?: face.also {
                // An entry without its face can have another object as its key.
                faces.remove(found.key)
                faces[found.key] = WeakReference(it)
            }
        }
    }

    private fun inUse(key: Any): FontFace? = synchronized(faces) { faces[key]?.get() }
}

/** One of the fonts of a [LoadedFont]. */
class FontFace private constructor(private val key: Any, val androidFont: Font, internal val native: FfiFont) {
    /** What the layout does in place of the glyphs and values that the font lacks. */
    val substitutions: Set<FontSubstitution> =
        callNative(androidFont) { native.substitutions() }.mapTo(mutableSetOf()) { it.toPublic() }

    internal companion object {
        fun of(source: FontSource, found: FoundFont): FontFace {
            val font = source.orNotFound { found.open() }
            if (font.ttcIndex < 0) {
                throw KotonException(
                    KotonException.Reason.FontUnreadable,
                    "$source: The data has no font at index ${font.ttcIndex}."
                )
            }
            // Another user of the font can have moved the position of its buffer.
            val data = font.buffer.duplicate().apply { clear() }
            val variations = font.axes.orEmpty().map { FfiVariation(it.tag, it.styleValue) }
            val native = callNative(font, source) { FfiFont(data, font.ttcIndex.toUInt(), variations) }
            return FontFace(found.key, font, native)
        }
    }
}

/** Calls [block], whose failures to read the font become those of [LoadedFont.load]. */
private inline fun <T> FontSource.orNotFound(block: FontSource.() -> T): T = try {
    block()
} catch (e: IOException) {
    throw notFound(e)
} catch (e: Resources.NotFoundException) {
    throw notFound(e)
} catch (e: SecurityException) {
    throw notFound(e)
}

private fun FontSource.notFound(cause: Exception) =
    KotonException(KotonException.Reason.FontNotFound, "$this cannot be opened.", cause)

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
