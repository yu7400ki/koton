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
import me.yu7400ki.koton.ffi.FfiLayout
import me.yu7400ki.koton.ffi.FfiPosition
import me.yu7400ki.koton.ffi.InternalException
import me.yu7400ki.koton.ffi.NoHandle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.nio.ByteBuffer

@RunWith(AndroidJUnit4::class)
class LoadedFontTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val options = LayoutOptions(fontSize = 20f)
    private val frame = LayoutFrame.grid(WritingMode.HorizontalTb, characters = 10, lines = 5)
    private val document = buildDocument { paragraph("AA") }

    @Test
    fun loadsTheFontOfACollection() {
        assertEquals(emptySet<FontSubstitution>(), loadTestFont("collection.ttc", index = 0).faces.single().substitutions)
        assertEquals(setOf(FontSubstitution.EmphasisMark), loadTestFont("collection.ttc", index = 1).faces.single().substitutions)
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
                val drawn = font.faces.single().androidFont.getGlyphBounds(run.glyphs.ids[0], paint, RectF())
                val laidOut = run.glyphs.positions[2] - run.glyphs.positions[0]
                assertEquals("$it", drawn, laidOut, 0.01f)
                laidOut
            }
        assertEquals(6, advances.toSet().size)
    }

    @Test
    fun axesThatTheFontLacksMakeNoDifference() {
        val expected = loadTestFont().layOut(document, options, frame).drawing.runs.single().glyphs
        val actual = loadTestFont(variations = axes(700f)).layOut(document, options, frame).drawing.runs.single().glyphs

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
    fun aSourceWithoutPermissionIsNotFound() {
        val denied = SecurityException("denied")
        val stream =
            object : InputStream() {
                override fun read(): Int = throw denied
            }

        val sources = listOf(OpenedFontSource { throw denied }, OpenedFontSource { error("${stream.readBytes().size}") })
        for (source in sources) {
            assertSame(denied, assertFails(Reason.FontNotFound) { load(source) }.cause)
            val set = FontSet(FontSource.of(testFont()), fallbacks = listOf(source))
            assertSame(denied, assertFails(Reason.FontNotFound) { load(set) }.cause)
        }
    }

    @Test
    fun aDefectOfASourceIsThrownAsItIs() {
        val defect = IllegalStateException("defect")

        val thrown = assertThrows(IllegalStateException::class.java) { load(OpenedFontSource { throw defect }) }
        assertSame(defect, thrown)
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
    fun theMessageHasTheGivenIndex() {
        for (index in listOf(-1, 2)) {
            val source = FontSource.file(testFontFile("collection.ttc"), index = index)
            val message = assertFails(Reason.FontUnreadable) { load(source) }.message.orEmpty()

            assertTrue(message, Regex("(?<!\\d)$index\\b").containsMatchIn(message))
        }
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

        assertFails(Reason.InvalidOption) { loadTestFont("variable.ttf", variations = axes(Float.NaN)) }
        assertFails(Reason.InvalidOption) { font.metrics(LayoutOptions(fontSize = 0f)) }
        assertFails(Reason.InvalidOption) { font.layOut(document, LayoutOptions(20f, Float.NaN), frame) }
        for (count in listOf(0, -1)) {
            val invalid = LayoutFrame.grid(WritingMode.VerticalRl, characters = count, lines = 1)
            assertFails(Reason.InvalidOption) { font.layOut(document, options, invalid) }
        }
    }

    @Test
    fun aValueOfTheDocumentThatIsNotValidHasItsPosition() {
        fun position(block: Int, offset: Int, append: BlocksBuilder.() -> Unit) {
            val document =
                buildDocument {
                    pageBreak()
                    append()
                }
            val exception = assertFails(Reason.InvalidDocument) { loadTestFont().layOut(document, options, frame) }
            assertEquals(TextPosition(block, offset), exception.position)
        }

        for (scale in listOf(0f, -1f, Float.NaN, Float.POSITIVE_INFINITY)) {
            position(1, 0) { paragraph("山", ParagraphFormat(scale = scale)) }
            position(1, 2) {
                paragraph {
                    text("𠮷")
                    decorated(scale = scale) { text("山") }
                }
            }
        }
        for (format in listOf(
            ParagraphFormat(lineHeightRatio = 0f),
            ParagraphFormat(indent = -1f),
            ParagraphFormat(endIndent = Float.NaN),
            ParagraphFormat(firstIndent = -1f),
            ParagraphFormat(restIndent = -1f),
            ParagraphFormat(lineSpan = -1),
            ParagraphFormat(linesBefore = -1),
            ParagraphFormat(linesAfter = Int.MIN_VALUE),
        )) {
            position(2, 0) {
                paragraph("山")
                paragraph("川", format)
            }
        }
        for (level in listOf(-1, 256)) {
            position(1, 0) { heading(level, "山") }
            position(1, 0) { heading(level, "") }
        }
        loadTestFont().layOut(buildDocument { heading(255, "山") }, options, frame)
        assertNull(assertFails(Reason.InvalidOption) { loadTestFont().metrics(LayoutOptions(0f)) }.position)
    }

    @Test
    fun aNameThatTheFontsDoNotHaveIsUnknownAtItsPlace() {
        val document =
            buildDocument {
                paragraph("山", ParagraphFormat(font = "bold"))
                paragraph {
                    text("𠮷")
                    decorated(font = "gothic") { text("山") }
                }
            }
        val fonts = FontSet(FontSource.of(testFont()), named = mapOf("bold" to FontSource.of(testFont("variable.ttf"))))

        val none = assertFails(Reason.UnknownFontName) { loadTestFont().layOut(document, options, frame) }
        assertEquals(TextPosition(0, 0), none.position)
        val one = assertFails(Reason.UnknownFontName) { LoadedFont.load(fonts).layOut(document, options, frame) }
        assertEquals(TextPosition(1, 2), one.position)
        assertTrue(one.message.orEmpty().contains("gothic"))
    }

    @Test
    fun theFacesAreInTheOrderInWhichTheyWereGiven() {
        val opened = mutableListOf<String>()

        fun source(name: String) = object : FontSource() {
            override fun open(): Font = testFont(name).also { opened += name }

            override fun equals(other: Any?) = other.toString() == name

            override fun hashCode() = name.hashCode()

            override fun toString() = name
        }
        val capitals =
            FontSet(
                body = source("capitals.ttf"),
                latin = source("latin.ttf"),
                fallbacks = listOf(source("symbols.ttf")),
                named = mapOf("ignored" to source("variable.ttf")),
            )
        val fonts =
            FontSet(
                body = source("complete.ttf"),
                latin = source("latin.ttf"),
                fallbacks = listOf(source("no-emphasis-marks.ttf"), source("symbols.ttf")),
                named = mapOf("capitals" to capitals, "again" to source("complete.ttf")),
            )

        val faces = LoadedFont.load(fonts).faces

        val names =
            listOf(
                "complete.ttf",
                "latin.ttf",
                "no-emphasis-marks.ttf",
                "symbols.ttf",
                "capitals.ttf",
                "latin.ttf",
                "symbols.ttf",
                "complete.ttf",
            )
        assertEquals(names.map { testFont(it) }, faces.map { it.androidFont })
        assertEquals(names.distinct(), opened)
        assertSame(faces[1], faces[5])
        assertEquals(setOf(FontSubstitution.EmphasisMark), faces[2].substitutions)
        assertEquals(emptySet<FontSubstitution>(), faces[0].substitutions)
    }

    @Test
    fun aSetNeedsAllOfItsFonts() {
        val body = FontSource.of(testFont())

        fun setsWith(file: File): List<FontSet> {
            val source = FontSource.file(file)
            return listOf(
                FontSet(source),
                FontSet(body, latin = source),
                FontSet(body, fallbacks = listOf(source)),
                FontSet(body, named = mapOf("bold" to source)),
            )
        }

        fun newFile(name: String) =
            File(context.cacheDir, "$name-${System.nanoTime()}.ttf").apply { deleteOnExit() }

        val missing = newFile("missing")
        val broken = newFile("broken").apply { writeBytes(testFontData("complete.ttf").also { it[0] = 9 }) }
        for ((file, reason) in listOf(missing to Reason.FontNotFound, broken to Reason.FontUnreadable)) {
            for (set in setsWith(file)) {
                val message = assertFails(reason) { LoadedFont.load(set) }.message.orEmpty()
                assertTrue(message, message.contains(file.name))
            }
        }

        missing.writeBytes(testFontData("complete.ttf"))
        for (set in setsWith(missing)) {
            assertTrue(LoadedFont.load(set).layOut(document, options, frame).lines.isNotEmpty())
        }
    }

    @Test
    fun theScaleOfTheLatinFontIsPositive() {
        val body = FontSource.of(testFont())
        for (scale in listOf(0f, Float.NaN)) {
            for (latin in listOf(null, FontSource.of(testFont("latin.ttf")))) {
                val font = LoadedFont.load(FontSet(body, latin, scale))
                assertFails(Reason.InvalidOption) { font.layOut(document, options, frame) }
            }
        }
        val sizes =
            listOf(null, 0.5f).map {
                val font = LoadedFont.load(FontSet(body, FontSource.of(testFont("latin.ttf")), it))
                font.layOut(document, options, frame).drawing.runs.single().size
            }
        assertEquals(10f, sizes[1])
        assertTrue(sizes[0] > 10f)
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
    fun aPanicOfALayoutIsAnInternalFailure() {
        val layout = loadTestFont().layOut(document, options, frame)
        val native =
            object : FfiLayout(NoHandle) {
                override fun lists() = layout.native.lists()

                override fun copyGlyphs(
                    run: UInt,
                    ids: ByteBuffer,
                    positions: ByteBuffer,
                    lineStarts: ByteBuffer,
                ) = layout.native.copyGlyphs(run, ids, positions, lineStarts)

                override fun hitTest(
                    page: UInt,
                    x: Float,
                    y: Float,
                ) = throw InternalException("")

                override fun caret(position: FfiPosition) = throw InternalException("")

                override fun rects(
                    start: FfiPosition,
                    end: FfiPosition,
                ) = throw InternalException("")
            }
        val panicking = DocumentLayout(document, layout.font, options, frame, native)

        assertFails(Reason.Internal) { panicking.hitTest(0, 0f, 0f) }
        assertFails(Reason.Internal) { panicking.caret(TextPosition.Start) }
        assertFails(Reason.Internal) { panicking.rects(PositionRange(TextPosition.Start, document.end)) }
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
        // The pair in two calls is one character, which the font lacks.
        assertEquals(setOf(0xFFFD, 0x20BB7), layout.missingCharacters.map { it.codePoint }.toSet())
    }

    private fun load(source: FontSpec) = LoadedFont.load(source)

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

private class OpenedFontSource(private val block: () -> Font) : FontSource() {
    override fun open(): Font = block()

    override fun equals(other: Any?): Boolean = this === other

    override fun hashCode(): Int = System.identityHashCode(this)
}
