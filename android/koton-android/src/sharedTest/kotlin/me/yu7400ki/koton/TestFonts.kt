package me.yu7400ki.koton

import android.graphics.fonts.Font
import android.graphics.fonts.FontVariationAxis
import java.io.File
import java.nio.ByteBuffer

/** Returns the data of the font [name], which consists of boxes. */
fun testFontData(name: String): ByteArray {
    val stream = checkNotNull(TestFonts::class.java.getResourceAsStream("/minimal/$name")) { name }
    return stream.use { it.readBytes() }
}

fun ByteArray.toDirectBuffer(): ByteBuffer = ByteBuffer.allocateDirect(size).put(this).apply { flip() }

fun testFont(
    name: String = "complete.ttf",
    index: Int = 0,
    variations: List<FontVariationAxis> = emptyList(),
): Font =
    Font
        .Builder(testFontData(name).toDirectBuffer())
        .setTtcIndex(index)
        .setFontVariationSettings(variations.toTypedArray())
        .build()

fun loadTestFont(
    name: String = "complete.ttf",
    index: Int = 0,
    variations: List<FontVariationAxis> = emptyList(),
): LoadedFont = LoadedFont.load(FontSource.of(testFont(name, index, variations)))

/** Writes the font [name] to a new file. */
fun testFontFile(name: String): File = temporaryFile(testFontData(name))

fun temporaryFile(data: ByteArray): File =
    File.createTempFile("koton", ".font").apply {
        deleteOnExit()
        writeBytes(data)
    }

private object TestFonts
