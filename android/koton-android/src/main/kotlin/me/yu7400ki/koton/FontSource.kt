package me.yu7400ki.koton

import android.content.Context
import android.graphics.fonts.Font
import android.graphics.fonts.FontVariationAxis
import androidx.annotation.FontRes
import androidx.annotation.WorkerThread
import java.io.File
import java.io.IOException

/**
 * Where a font comes from. Two sources are equal when they name the same font,
 * and an equal source is not opened again.
 */
abstract class FontSource {
    @WorkerThread
    @Throws(IOException::class)
    abstract fun open(): Font

    abstract override fun equals(other: Any?): Boolean

    abstract override fun hashCode(): Int

    companion object {
        fun asset(
            context: Context,
            path: String,
            index: Int = 0,
            variations: List<FontVariationAxis> = emptyList()
        ): FontSource {
            val assets = context.applicationContext.assets
            return NamedFontSource("asset", path, index, variations.toList()) { Font.Builder(assets, path) }
        }

        fun resource(
            context: Context,
            @FontRes id: Int,
            index: Int = 0,
            variations: List<FontVariationAxis> = emptyList()
        ): FontSource {
            val resources = context.applicationContext.resources
            return NamedFontSource("resource", id, index, variations.toList()) { Font.Builder(resources, id) }
        }

        fun file(file: File, index: Int = 0, variations: List<FontVariationAxis> = emptyList()): FontSource =
            NamedFontSource("file", file, index, variations.toList()) { Font.Builder(file) }

        fun of(font: Font): FontSource = GivenFontSource(font)
    }
}

/** The font [index] with [variations] in the file that [name] stands for among the files of its [kind]. */
private class NamedFontSource(
    private val kind: String,
    private val name: Any,
    private val index: Int,
    private val variations: List<FontVariationAxis>,
    private val builder: () -> Font.Builder
) : FontSource() {
    override fun open(): Font {
        val builder = builder().setTtcIndex(index)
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

    override fun equals(other: Any?): Boolean = other is GivenFontSource && other.font == font

    override fun hashCode(): Int = font.hashCode()
}
