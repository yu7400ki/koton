package me.yu7400ki.koton

import android.content.res.Resources
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.fonts.Font
import android.graphics.fonts.FontVariationAxis
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import me.yu7400ki.koton.KotonException.Reason
import me.yu7400ki.koton.ffi.FfiException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.io.IOException
import java.nio.ByteBuffer

@RunWith(AndroidJUnit4::class)
class LoadedFontTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val options = LayoutOptions(fontSize = 20f)
    private val frame = LayoutFrame.grid(WritingMode.HorizontalTb, characters = 10, lines = 5)
    private val document = buildDocument { paragraph("AA") }

    @Test
    fun loadsTheFontOfACollection() {
        assertEquals(emptySet<FontSubstitution>(), loadTestFont("collection.ttc", index = 0).substitutions)
        assertEquals(setOf(FontSubstitution.SesameMark), loadTestFont("collection.ttc", index = 1).substitutions)
    }

    @Test
    fun laysOutWithTheAdvancesOfTheDrawnFont() {
        val variations =
            listOf(
                emptyList(),
                axes(400f),
                axes(650f),
                axes(900f),
                axes(5000f),
                axes(500f) + axes(800f),
                axes(800f) + axes(500f),
                listOf(FontVariationAxis("wdth", 50f)) + axes(700f),
            )
        val advances =
            variations.map {
                val font = loadTestFont("variable.ttf", variations = it)
                val run = font.layOut(document, options, frame).drawing.runs.single()
                val paint = Paint(Paint.LINEAR_TEXT_FLAG).apply { textSize = run.size }
                val drawn = font.androidFont.getGlyphBounds(run.ids[0], paint, RectF())
                val laidOut = run.positions[2] - run.positions[0]
                assertEquals("$it", drawn, laidOut, 0.01f)
                laidOut
            }
        assertEquals(6, advances.toSet().size)
    }

    @Test
    fun axesThatTheFontLacksMakeNoDifference() {
        val expected = loadTestFont().layOut(document, options, frame).drawing.runs.single()
        val actual = loadTestFont(variations = axes(700f)).layOut(document, options, frame).drawing.runs.single()

        assertTrue(expected.ids.contentEquals(actual.ids))
        assertTrue(expected.positions.contentEquals(actual.positions))
    }

    @Test
    fun thePositionOfTheBufferMakesNoDifference() {
        val font = testFont()
        font.buffer.position(100)
        font.buffer.limit(200)

        val loaded = LoadedFont.load(FontSource.of(font))

        assertEquals(0, loaded.layOut(document, options, frame).missingCharacters.size)
        assertEquals(100, font.buffer.position())
    }

    @Test
    fun aSourceThatCannotBeOpenedIsNotFound() {
        val missing = File(context.cacheDir, "missing")

        assertTrue(assertFails(Reason.FontNotFound) { load(FontSource.file(missing)) }.cause is IOException)
        assertTrue(assertFails(Reason.FontNotFound) { load(FontSource.asset(context, "no")) }.cause is IOException)
        val resource = assertFails(Reason.FontNotFound) { load(FontSource.resource(context, 0x7F_FF_FF_FF)) }
        assertTrue(resource.cause is Resources.NotFoundException)
    }

    @Test
    fun dataWithoutAFontIsUnreadable() {
        val files = listOf(ByteArray(0), "text".toByteArray(), ByteArray(200) { -1 }, testFontData("cff.otf").copyOf(300))

        for (data in files) {
            assertFails(Reason.FontUnreadable) { load(FontSource.file(temporaryFile(data))) }
        }
        assertFails(Reason.FontUnreadable) { load(FontSource.file(testFontFile("collection.ttc"), index = 2)) }
    }

    @Test
    fun aFontWithoutARequiredTableIsUnsupported() {
        val data = testFontData("complete.ttf")
        val tag = String(data, Charsets.ISO_8859_1).indexOf("cmap")
        data[tag] = 'x'.code.toByte()

        assertFails(Reason.FontUnsupported) { load(FontSource.file(temporaryFile(data))) }
    }

    @Test
    fun valuesThatAreNotFiniteAreInvalid() {
        val font = loadTestFont()

        assertFails(Reason.InvalidOptions) { loadTestFont("variable.ttf", variations = axes(Float.NaN)) }
        assertFails(Reason.InvalidOptions) { font.metrics(LayoutOptions(fontSize = 0f)) }
        assertFails(Reason.InvalidOptions) { font.layOut(document, LayoutOptions(20f, Float.NaN), frame) }
        for (count in listOf(0, -1)) {
            val invalid = LayoutFrame.grid(WritingMode.VerticalRl, characters = count, lines = 1)
            assertFails(Reason.InvalidOptions) { font.layOut(document, options, invalid) }
        }
    }

    @Test
    fun aTextBeyondTheLimitIsTooLarge() {
        assertFails(Reason.TooLarge) { callNative { throw FfiException.TooLarge() } }
    }

    @Test
    fun aPanicIsAnInternalFailure() {
        val native = loadTestFont().layOut(document, options, frame).native
        val empty = ByteBuffer.allocateDirect(0)

        assertFails(Reason.Internal) { callNative { native.copyGlyphs(99u, empty, empty, empty) } }
    }

    @Test
    fun anExceptionOfTheSourceReachesTheCaller() {
        val own = KotonException(Reason.FontUnreadable)
        val source =
            object : FontSource() {
                override fun open(): Font = throw own

                override fun equals(other: Any?) = other === this

                override fun hashCode() = 0
            }

        assertSame(own, assertFails(Reason.FontUnreadable) { load(source) })
        assertNull(own.cause)
    }

    @Test
    fun loneSurrogatesAreReplaced() {
        val document =
            buildDocument {
                paragraph {
                    text("\uD842A\uDFB7")
                    ruby("A\uD842", "\uDFB7")
                    text("\uDFB7A")
                }
            }

        val layout = loadTestFont().layOut(document, options, frame)

        assertEquals(TextPosition(0, 7), layout.hitTest(0, 1000f, layout.lines[0].rect.centerY())?.position)
        // The surrogates around offset 5 are a pair in the document, but two characters of different runs in the layout.
        assertEquals(layout.caret(TextPosition(0, 4))?.rect, layout.caret(TextPosition(0, 5))?.rect)
        assertEquals(setOf(0xFFFD), layout.missingCharacters.map { it.codePoint }.toSet())
    }

    private fun load(source: FontSource) = LoadedFont.load(source)

    private fun axes(weight: Float) = listOf(FontVariationAxis("wght", weight))

    private fun assertFails(
        reason: Reason,
        block: () -> Unit,
    ): KotonException {
        val exception = assertThrows(KotonException::class.java) { block() }
        assertEquals(reason, exception.reason)
        return exception
    }
}
