package me.yu7400ki.koton

import android.graphics.fonts.Font
import android.graphics.fonts.FontVariationAxis
import java.io.File
import java.nio.ByteBuffer
import org.json.JSONArray
import org.json.JSONObject

/** Returns the data of the font [name], which consists of boxes. */
fun testFontData(name: String): ByteArray = testResource("/minimal/$name")

/** Returns the text of the table [name], which the tests of Rust read too. */
fun testTable(name: String): String = String(testResource("/$name"), Charsets.UTF_8)

private fun testResource(path: String): ByteArray =
    checkNotNull(TestResources::class.java.getResourceAsStream(path)) { path }.use { it.readBytes() }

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

private object TestResources

fun JSONArray.objects(): List<JSONObject> = List(length()) { getJSONObject(it) }
