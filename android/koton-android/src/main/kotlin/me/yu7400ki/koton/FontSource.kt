package me.yu7400ki.koton

import android.content.Context
import android.graphics.Paint
import android.graphics.Typeface
import android.graphics.fonts.Font
import android.graphics.fonts.FontVariationAxis
import android.graphics.text.PositionedGlyphs
import android.graphics.text.TextRunShaper
import android.os.Build
import android.os.ParcelFileDescriptor
import android.system.ErrnoException
import android.system.Os
import android.util.TypedValue
import androidx.annotation.FontRes
import androidx.annotation.WorkerThread
import java.io.Closeable
import java.io.File
import java.io.IOException
import java.util.Locale

/** The fonts of a document: a [FontSource], or a [FontSet] of several. */
abstract class FontSpec internal constructor()

/**
 * Several fonts for one document. Two sets with equal values are equal.
 *
 * @param body the font of all characters that the others are not for.
 * @param latin the font of Western letters, digits, signs, and spaces. Its capitals are as high as those of [body].
 * @param latinScale the size of [latin] as a multiple of the font size, in place of the one that makes its capitals as
 * high as those of [body].
 * @param fallbacks the fonts for the characters that the fonts before them have no glyph for.
 * @param named the fonts of the text with each name. The characters that they have no glyph for are in the fonts of this
 * set. A layout with fonts for [Unnamed] fails.
 */
class FontSet(
    val body: FontSource,
    val latin: FontSource? = null,
    val latinScale: Float? = null,
    fallbacks: List<FontSource> = emptyList(),
    named: Map<String, FontSpec> = emptyMap()
) : FontSpec() {
    val fallbacks: List<FontSource> = fallbacks.toList()
    val named: Map<String, FontSpec> = named.toMap()

    private val values get() = listOf(body, latin, latinScale, fallbacks, named)

    override fun equals(other: Any?): Boolean = other is FontSet && other.values == values

    override fun hashCode(): Int = values.hashCode()

    companion object {
        /**
         * The name that stands for the fonts without a name, which a part of a paragraph with a named font can have. It
         * is the empty string, so that an empty name in a saved document stands for the same fonts.
         */
        val Unnamed: String = ""
    }
}

/**
 * Where a font comes from. Two sources are equal when they name the same font. The font of an equal source that is in
 * use is not opened again, unless there is another font in its place now.
 *
 * A font in use reads its file or its buffer in place, so neither may be written to.
 */
abstract class FontSource : FontSpec() {
    @WorkerThread
    @Throws(IOException::class)
    abstract fun open(): Font

    /** Finds the font that [open] returns now. */
    internal open fun find(): FoundFont = FoundFont(this) { open() }

    abstract override fun equals(other: Any?): Boolean

    abstract override fun hashCode(): Int

    companion object {
        fun asset(
            context: Context,
            path: String,
            index: Int = 0,
            variations: List<FontVariationAxis> = emptyList()
        ): FontSource {
            val application = context.applicationContextOrThis
            val assets = application.assets
            val packageName = application.packageName
            return NamedFontSource("asset", path, index, variations.toList()) {
                FoundFile(packageName) { Font.Builder(assets, path) }
            }
        }

        fun resource(
            context: Context,
            @FontRes id: Int,
            index: Int = 0,
            variations: List<FontVariationAxis> = emptyList()
        ): FontSource {
            val application = context.applicationContextOrThis
            val resources = application.resources
            val packageName = application.packageName
            return NamedFontSource("resource", id, index, variations.toList()) {
                // The configuration decides which file the resource is.
                val value = TypedValue().also { resources.getValue(id, it, true) }
                FoundFile(listOf(packageName, value.assetCookie, value.string?.toString())) {
                    Font.Builder(resources, id)
                }
            }
        }

        /**
         * The font in [file], which may not be written to while the font is in use.
         *
         * Write a new version of the font to another file. A source of the path of that file changes the text on the
         * screen to the new version. The new file can also be renamed to the path of [file], and the next
         * [LoadedFont.load] of an equal source opens it.
         */
        fun file(file: File, index: Int = 0, variations: List<FontVariationAxis> = emptyList()): FontSource =
            NamedFontSource("file", file, index, variations.toList()) { openFile(file) }

        fun of(font: Font): FontSource = GivenFontSource(font)

        /**
         * The font that the device draws Japanese characters of [family] with, such as `serif`.
         *
         * @param weight the boldness, from 1 to 1000. The usual one is 400, and that of bold characters is 700.
         */
        fun system(family: String, weight: Int = 400): FontSource {
            require(weight in 1..1000) { "The weight $weight is not from 1 to 1000." }
            return SystemFontSource(family, weight)
        }
    }
}

/** The context of the application, which a context for the files of another package lacks. */
private val Context.applicationContextOrThis: Context get() = applicationContext ?: this

/**
 * A font that [open] opens until this is closed.
 *
 * @param key equal to that of another found font only when both have the same data and are read in the same way.
 */
internal class FoundFont(val key: Any, private val file: Closeable? = null, val open: () -> Font) : Closeable {
    override fun close() {
        file?.close()
    }
}

/**
 * A file with fonts that [builder] reads until [descriptor] is closed.
 *
 * @param state what differs between the files, and between the contents of one file, that a source can stand for.
 */
private class FoundFile(val state: Any, val descriptor: Closeable? = null, val builder: () -> Font.Builder)

/** Opens [file], so that the state is that of the data even when another file takes its place. */
private fun openFile(file: File): FoundFile {
    val descriptor = ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
    val status =
        try {
            Os.fstat(descriptor.fileDescriptor)
        } catch (e: ErrnoException) {
            descriptor.close()
            throw IOException(e)
        }
    // An app can set the time of the last modification, but not that of the last change.
    val state = status.run { listOf(st_dev, st_ino, st_size, st_mtim, st_ctim) }
    return FoundFile(state, descriptor) { Font.Builder(descriptor) }
}

/** The font [index] with [variations] in the file that [name] stands for among the files of its [kind]. */
private class NamedFontSource(
    private val kind: String,
    private val name: Any,
    private val index: Int,
    private val variations: List<FontVariationAxis>,
    private val findFile: () -> FoundFile
) : FontSource() {
    override fun open(): Font = find().use { it.open() }

    override fun find(): FoundFont {
        val file = findFile()
        return FoundFont(this to file.state, file.descriptor) { build(file.builder()) }
    }

    private fun build(builder: Font.Builder): Font {
        builder.setTtcIndex(index)
        if (variations.isNotEmpty()) {
            builder.setFontVariationSettings(variations.toTypedArray())
        }
        return try {
            builder.build()
        } catch (e: RuntimeException) {
            // The builder reads the data of the file without checks of its size.
            throw KotonException(KotonException.Reason.FontUnreadable, "$this is not a font.", e)
        }
    }

    override fun equals(other: Any?): Boolean = other is NamedFontSource &&
        other.kind == kind &&
        other.name == name &&
        other.index == index &&
        other.variations == variations

    override fun hashCode(): Int = listOf(kind, name, index, variations).hashCode()

    override fun toString(): String = "The font $index of the $kind $name"
}

private class GivenFontSource(private val font: Font) : FontSource() {
    override fun open(): Font = font

    override fun find(): FoundFont = FoundFont(Key(font)) { font }

    override fun equals(other: Any?): Boolean = other is GivenFontSource && other.font == font

    override fun hashCode(): Int = font.hashCode()

    override fun toString(): String = "The given font"

    /** Equal only for one instance, because the comparison of two reads all of their data. */
    private class Key(private val font: Font) {
        override fun equals(other: Any?): Boolean = other is Key && other.font === font

        override fun hashCode(): Int = System.identityHashCode(font)
    }
}

/** The font with which the device draws Japanese characters of [family] with [weight]. */
private class SystemFontSource(private val family: String, private val weight: Int) : FontSource() {
    override fun open(): Font {
        val paint =
            Paint().apply {
                typeface = Typeface.create(Typeface.create(family, Typeface.NORMAL), weight, false)
                // Without it, the font can be one for the characters of another language.
                textLocale = Locale.JAPANESE
            }
        val glyphs = TextRunShaper.shapeTextRun(SAMPLE, 0, SAMPLE.length, 0, SAMPLE.length, 0f, 0f, false, paint)
        val font = glyphs.getFont(0)
        // Newer versions give a variable font its weight apart from the font.
        val override =
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.VANILLA_ICE_CREAM) {
                glyphs.getWeightOverride(0)
            } else {
                PositionedGlyphs.NO_OVERRIDE
            }
        return if (override == PositionedGlyphs.NO_OVERRIDE) font else font.withWeight(override)
    }

    private fun Font.withWeight(value: Float): Font {
        val others = axes.orEmpty().filter { it.tag != WEIGHT_AXIS }
        val variations = others + FontVariationAxis(WEIGHT_AXIS, value)
        return Font.Builder(this).setFontVariationSettings(variations.toTypedArray()).build()
    }

    override fun equals(other: Any?): Boolean =
        other is SystemFontSource && other.family == family && other.weight == weight

    override fun hashCode(): Int = listOf(family, weight).hashCode()

    override fun toString(): String = "The font of the device for $family of the weight $weight"

    private companion object {
        const val SAMPLE = "永"
        const val WEIGHT_AXIS = "wght"
    }
}
