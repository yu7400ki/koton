package me.yu7400ki.koton

import android.content.res.Resources
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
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
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.lang.ref.ReferenceQueue
import java.lang.ref.WeakReference
import java.nio.ByteBuffer
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors

@RunWith(AndroidJUnit4::class)
class LoadedFontTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val options = LayoutOptions(fontSize = 20f)
    private val frame = LayoutFrame.grid(WritingMode.HorizontalTb, characters = 10, lines = 5)
    private val document = buildDocument { paragraph("AA") }
    private val released = ReferenceQueue<Any>()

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
        for (invalid in listOf(LayoutOptions(20f, noteScale = 0f), LayoutOptions(20f, noteIndent = -1f))) {
            assertFails(Reason.InvalidOption) { font.layOut(document, invalid, frame) }
        }
        for (count in listOf(0, -1)) {
            val invalid = LayoutFrame.grid(WritingMode.VerticalRl, characters = count, lines = 1)
            assertFails(Reason.InvalidOption) { font.layOut(document, options, invalid) }
            assertFails(Reason.InvalidOption) { font.layOut(document, options, frame.withColumns(count)) }
        }
    }

    @Test
    fun aContinuousFrameHasNoColumns() {
        val frame = LayoutFrame.continuous(100f)
        assertEquals(frame, frame.withColumns(2))
        assertEquals(frame, frame.withColumns(-1, Float.NaN))
        val pages = LayoutFrame.grid(WritingMode.VerticalRl, 4, 4)
        assertEquals(pages.withColumns(2), pages.withColumns(2, 2f))
        assertEquals(pages.withColumns(2).hashCode(), pages.withColumns(2, 2f).hashCode())
        val frames = listOf(pages, pages.withColumns(2), pages.withColumns(3), pages.withColumns(2, 1f))
        assertEquals(frames.size, frames.toSet().size)
    }

    @Test
    fun theColumnsOfAPageHaveTheGapBetweenThem() {
        val document = buildDocument { paragraph("山".repeat(20)) }
        val pages = LayoutFrame.page(WritingMode.HorizontalTb, 210f, 40f)
        val layouts = listOf(pages.withColumns(2, 0.5f), pages.withColumns(2, 1.5f), pages.withColumns(2))
        val places =
            layouts.map { frame ->
                val lines = loadTestFont().layOut(document, options, frame).run { linesOf(0).map { lines[it] } }
                lines.map { Triple(it.range.start.offset, it.rect.left, it.rect.right) }
            }

        // The last half of an em is for punctuation, so that the columns have 95, 85, and 80 pixels.
        assertEquals(listOf(Triple(0, 0f, 80f), Triple(4, 105f, 185f)), places[0])
        assertEquals(listOf(Triple(0, 0f, 80f), Triple(4, 115f, 195f)), places[1])
        assertEquals(listOf(Triple(0, 0f, 80f), Triple(4, 120f, 200f)), places[2])
    }

    @Test
    fun theNarrowestColumnHoldsACharacter() {
        val document = buildDocument { paragraph("山".repeat(20)) }
        val pages = LayoutFrame.page(WritingMode.HorizontalTb, 100f, 100f)
        val layouts = listOf(2, 40).map { loadTestFont().layOut(document, options, pages.withColumns(it, 0f)) }

        assertEquals(listOf(2, 1), layouts.map { layout -> layout.lines.first().range.end.offset })
        for (layout in layouts) {
            assertEquals(100f to 100f, layout.pageWidth to layout.pageHeight)
        }
    }

    @Test
    fun theMessageOfAnInvalidValueNamesTheParameter() {
        fun assertNamed(
            name: String,
            reason: Reason = Reason.InvalidOption,
            block: () -> Unit,
        ) {
            val message = checkNotNull(assertFails(reason, block).message)
            assertTrue(message, message.startsWith("`$name` cannot be "))
        }
        val font = loadTestFont()
        val latin = FontSource.of(testFont("latin.ttf"))

        assertNamed("fontSize") { font.metrics(LayoutOptions(0f)) }
        assertNamed("lineHeight") { font.metrics(LayoutOptions(20f, lineHeight = 0f)) }
        assertNamed("noteScale") { font.layOut(document, LayoutOptions(20f, noteScale = 0f), frame) }
        assertNamed("noteIndent") { font.layOut(document, LayoutOptions(20f, noteIndent = -1f), frame) }
        assertNamed("gap") { font.layOut(document, options, frame.withColumns(1, -1f)) }
        for (count in listOf(0, -1, Int.MIN_VALUE)) {
            val mode = WritingMode.VerticalRl
            for ((name, invalid) in listOf(
                "characters" to LayoutFrame.grid(mode, count, 1),
                "lines" to LayoutFrame.grid(mode, 1, count),
                "count" to LayoutFrame.grid(mode, 1, 1).withColumns(count),
                "count" to frame.withColumns(count),
            )) {
                val exception = assertFails(Reason.InvalidOption) { font.layOut(document, options, invalid) }
                assertEquals("`$name` cannot be $count", exception.message)
            }
        }
        assertNamed("lineLength") { font.layOut(document, options, LayoutFrame.continuous(0f)) }
        assertNamed("latinScale") {
            LoadedFont.load(FontSet(latin, latin, latinScale = 0f)).layOut(document, options, frame)
        }
        for ((name, format) in listOf(
            "scale" to ParagraphFormat(scale = 0f),
            "lineHeightRatio" to ParagraphFormat(lineHeightRatio = 0f),
            "lineSpan" to ParagraphFormat(lineSpan = -1),
            "endIndent" to ParagraphFormat(endIndent = -1f),
            "firstIndent" to ParagraphFormat(firstIndent = -1f),
            "restIndent" to ParagraphFormat(restIndent = -1f),
            "linesBefore" to ParagraphFormat(linesBefore = -1),
        )) {
            val invalid = buildDocument { paragraph("山", format) }
            assertNamed(name, Reason.InvalidDocument) { font.layOut(invalid, options, frame) }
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
        for (indent in listOf(-1f, Float.NaN, Float.POSITIVE_INFINITY)) {
            position(1, 2) {
                paragraph {
                    text("𠮷")
                    alignEnd(indent)
                    text("山")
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
        position(1, 2) {
            paragraph {
                text("𠮷")
                noteMark("1", 0)
                noteMark("2", -1)
            }
        }
        for (scale in listOf(0f, -1f, Float.NaN, Float.POSITIVE_INFINITY)) {
            position(1, 0) { table(scale = scale) { row("山") } }
        }
        position(1, 0) { table(headerColumns = -1) { row("山") } }
        for (append in listOf<RowBuilder.() -> Unit>(
            { cell { decorated(scale = 0f) { text("山") } } },
            { cell("山", ParagraphFormat(indent = -1f)) },
            { cell("山", ParagraphFormat(linesBefore = -1)) },
            { cell { noteMark("1", -1) } },
        )) {
            position(1, 6) {
                table {
                    row {
                        cell("𠮷")
                        append()
                    }
                    headerRow("山")
                }
            }
        }
        for (image in invalidImages()) {
            position(2, 0) {
                paragraph("山")
                image(image.key, image.width, image.height)
            }
            position(1, 2) {
                paragraph {
                    text("𠮷")
                    image("川", image)
                }
            }
            position(1, 6) {
                table {
                    headerRow("山")
                    row {
                        cell("𠮷")
                        cell { image("川", image) }
                    }
                }
            }
        }
        loadTestFont().layOut(buildDocument { heading(255, "山") }, options, frame)
        assertNull(assertFails(Reason.InvalidOption) { loadTestFont().metrics(LayoutOptions(0f)) }.position)
    }

    @Test
    fun aValueOfANoteThatIsNotValidHasItsPosition() {
        for (append in listOf<ParagraphBuilder.() -> Unit>(
            { decorated(scale = 0f) { text("山") } },
            { noteMark("1", Int.MIN_VALUE) },
            { image("川", Block.Image("a", 0f, 1f)) },
        )) {
            val document =
                buildDocument {
                    note("山")
                    note {
                        pageBreak()
                        paragraph {
                            text("𠮷")
                            append()
                        }
                    }
                }
            for (note in listOf(null, 0, 1, 2)) {
                val exception =
                    assertFails(Reason.InvalidDocument) {
                        val font = loadTestFont()
                        if (note == null) {
                            font.layOut(document, options, frame)
                        } else {
                            font.layOutNote(document, note, options, frame)
                        }
                    }
                assertEquals(TextPosition(1, 2, note = 1), exception.position)
            }
        }
    }

    /** Returns images with a length that is not valid, beside a valid one and beside an unknown one. */
    private fun invalidImages() =
        listOf(0f, -1f, Float.NaN, Float.POSITIVE_INFINITY).flatMap {
            listOf(
                Block.Image("a", it, 1f),
                Block.Image("a", 1f, it),
                Block.Image("a", it, null),
                Block.Image("a", null, it),
            )
        }

    @Test
    fun theMessageOfAnInvalidImageNamesItsLength() {
        for (image in invalidImages()) {
            val exception =
                assertFails(Reason.InvalidDocument) {
                    loadTestFont().layOut(buildDocument { image(image.key, image.width, image.height) }, options, frame)
                }
            val name = if (image.width == null || image.width == 1f) "height" else "width"
            val message = checkNotNull(exception.message)
            assertTrue(message, message.startsWith("`$name` cannot be "))
        }
        val unknown = buildDocument { image("a") }
        assertFails(Reason.InvalidDocument) { loadTestFont().layOut(unknown.withImageSize("a", 0f, 0f), options, frame) }
        for (image in listOf(Block.Image("a"), Block.Image("a", 1f, null), Block.Image("a", null, 1f))) {
            val layout = loadTestFont().layOut(buildDocument { image(image.key, image.width, image.height) }, options, frame)
            assertEquals(loadTestFont().layOut(unknown, options, frame).images.single().rect, layout.images.single().rect)
        }
    }

    @Test
    fun aLineHeightBelowTheFontSizeIsInvalid() {
        val font = loadTestFont()
        val invalid = LayoutOptions(20f, lineHeight = 1.7f)
        val expected =
            "`lineHeight` 1.7 is less than `fontSize` 20; it is a distance in pixels and not a multiple of `fontSize`"

        assertEquals(expected, assertFails(Reason.InvalidOption) { font.metrics(invalid) }.message)
        assertEquals(expected, assertFails(Reason.InvalidOption) { font.layOut(document, invalid, frame) }.message)
        assertEquals(20f, font.metrics(LayoutOptions(20f, lineHeight = 20f)).lineHeight)
    }

    @Test
    fun aNoteThatTheDocumentLacksHasNoLines() {
        val document =
            buildDocument {
                note("山")
                paragraph { noteMark("1", 0) }
            }

        for (note in listOf(-1, Int.MIN_VALUE, 1, Int.MAX_VALUE)) {
            val layout = loadTestFont().layOutNote(document, note, options, frame)
            assertTrue(layout.isBlank)
            assertEquals(0, layout.pageCount)
            assertNull(layout.lineOf(TextPosition(0, 0, 0)))
        }
        assertEquals(1, loadTestFont().layOutNote(document, 0, options, frame).lines.size)
    }

    @Test
    fun aBlockAloneHasTheSizeOfItsPart() {
        val document =
            buildDocument {
                paragraph("山川")
                pageBreak()
                table(scale = 1f) { row("山") }
                note { paragraph("川") }
                note {}
            }
        val font = loadTestFont()
        for ((position, block) in listOf(
            TextPosition.Start to TextPosition.Start,
            TextPosition(0, 1) to TextPosition.Start,
            TextPosition(2, 0) to TextPosition(2, 0),
            TextPosition(9, 0) to TextPosition(2, 0),
            TextPosition(-1, 0) to TextPosition(2, 0),
            TextPosition(0, 0, note = 0) to TextPosition(0, 0, note = 0),
        )) {
            val layout = font.layOutBlock(document, position, options, frame)
            assertEquals("$position", block, layout.lines.single().range.start)
            assertEquals("$position", options.fontSize, layout.drawing.runs.single().size)
        }
        for ((document, position) in listOf(
            document to TextPosition(1, 0),
            document to TextPosition(0, 0, note = 1),
            Document(emptyList()) to TextPosition.Start,
        )) {
            val layout = font.layOutBlock(document, position, options, frame)
            assertTrue(layout.isBlank)
            assertEquals(0, layout.pageCount)
            assertNull(layout.lineOf(position))
            assertNull(layout.rangeOf(0..0))
        }
        val exception =
            assertFails(Reason.InvalidDocument) {
                val invalid =
                    buildDocument {
                        paragraph("山")
                        paragraph("山", ParagraphFormat(indent = -1f))
                    }
                font.layOutBlock(invalid, TextPosition.Start, options, frame)
            }
        assertEquals(TextPosition(1, 0), exception.position)
    }

    @Test
    fun aHiddenNoteWithoutAMarkIsAtTheLastLine() {
        val document =
            buildDocument {
                note("山")
                table {
                    headerRow("山")
                    repeat(30) { row("川") }
                }
            }
        val options = LayoutOptions(20f, notePlacement = NotePlacement.Hidden)
        val layout = loadTestFont().layOut(document, options, LayoutFrame.grid(WritingMode.VerticalRl, 10, 10))

        assertTrue(layout.lines.any { it.isRepeated })
        val position = TextPosition(0, 0, note = 0)
        assertEquals(layout.lines.lastIndex, layout.lineOf(position))
        val last = layout.lines.last()
        val caret = checkNotNull(layout.caret(position))
        assertEquals(last.page to layout.lines.lastIndex, caret.page to caret.line)
        assertEquals(last.page, layout.pageOf(position))
    }

    @Test
    fun aHiddenNoteIsAtItsFirstMark() {
        val document =
            buildDocument {
                note("山")
                paragraph("山")
                repeat(2) { paragraph { noteMark("1", 0) } }
            }
        val layout = loadTestFont().layOut(document, LayoutOptions(20f, notePlacement = NotePlacement.Hidden), frame)
        val position = TextPosition(0, 0, note = 0)

        assertEquals(layout.noteMarks.first().line, layout.lineOf(position))
        assertNotEquals(layout.noteMarks.first().line, layout.noteMarks.last().line)
        assertEquals(layout.caret(position)?.line, layout.lineOf(position))
    }

    @Test
    fun theOptionsSetTheSizeAndTheIndentOfTheNotes() {
        val document = buildDocument { note("山") }
        val frame = LayoutFrame.continuous(200f)
        val options = LayoutOptions(20f, noteScale = 0.5f, noteIndent = 3f)

        val amongTheBody = loadTestFont().layOut(document, options, frame)
        val alone = loadTestFont().layOutNote(document, 0, options, frame)

        assertEquals(listOf(10f, 20f), listOf(amongTheBody, alone).map { it.drawing.runs.single().size })
        assertEquals(listOf(60f, 0f), listOf(amongTheBody, alone).map { it.lines.single().rect.left })
    }

    @Test
    fun onlyTheNotesAtTheEndsOfThePagesHaveNoIndent() {
        assertEquals(listOf(2f, 2f, 0f, 2f), NotePlacement.entries.map { LayoutOptions(20f, notePlacement = it).noteIndent })
        assertEquals(1f, LayoutOptions(20f, notePlacement = NotePlacement.PageEnd, noteIndent = 1f).noteIndent)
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
    fun aPartOfANamedTextCanHaveTheFontsWithoutAName() {
        val fonts = FontSet(FontSource.of(testFont()), named = mapOf("bold" to FontSource.of(testFont("variable.ttf"))))
        val document =
            buildDocument {
                paragraph(ParagraphFormat(font = "bold")) {
                    text("山")
                    decorated(font = FontSet.Unnamed) {
                        text("山")
                        decorated(scale = 2f) { text("山") }
                        decorated(font = "bold") { text("山") }
                        text("山")
                    }
                    text("山")
                }
            }
        val font = LoadedFont.load(fonts)

        val runs = font.layOut(document, options, LayoutFrame.continuous(400f)).drawing.runs

        val glyphs =
            runs.flatMap { run ->
                run.glyphs.ids.indices.map { run.glyphs.positions[it * 2] to font.faces.indexOf(run.face) }
            }
        assertEquals(listOf(1, 0, 0, 1, 0, 1), glyphs.sortedBy { it.first }.map { it.second })
    }

    @Test
    fun fontsCannotHaveTheNameOfThoseWithoutOne() {
        val source = FontSource.of(testFont())
        val font = LoadedFont.load(FontSet(source, named = mapOf(FontSet.Unnamed to source)))

        val exception = assertFails(Reason.InvalidOption) { font.layOut(document, options, frame) }

        assertNull(exception.position)
        assertTrue(exception.message.orEmpty().contains("empty name"))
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
    fun setsShareTheFontsOfEqualSources() {
        val file = testFontFile("variable.ttf")

        fun source(weight: Float) = FontSource.file(file, variations = axes(weight))
        val latin = FontSource.of(testFont("latin.ttf"))

        val one = LoadedFont.load(source(400f))
        repeat(3) { System.gc() }
        val two = LoadedFont.load(FontSet(source(400f), latin, named = mapOf("bold" to source(700f))))

        assertSame(one.faces.single(), two.faces[0])
        assertNotSame(two.faces[0], two.faces[2])
        assertEquals(700f, two.faces[2].androidFont.axes?.single()?.styleValue)
    }

    @Test
    fun onlyTheSameInstanceOfAGivenFontIsShared() {
        val font = testFont()
        val first = LoadedFont.load(FontSource.of(font)).faces.single()

        assertSame(first, LoadedFont.load(FontSource.of(font)).faces.single())
        assertNotSame(first, LoadedFont.load(FontSource.of(testFont())).faces.single())
    }

    @Test
    fun aFontIsReleasedAfterItsLastLayout() {
        val opened = mutableListOf<WeakReference<Font>>()
        val source = OpenedFontSource { testFont().also { opened += WeakReference(it, released) } }

        // The references of a function that has returned do not keep the font.
        fun layOutTwice() {
            val layout = LoadedFont.load(source).layOut(document, options, frame)
            repeat(3) { System.gc() }
            assertNotNull(layout.hitTest(0, 0f, 0f))
            assertSame(layout.font.faces.single(), LoadedFont.load(source).faces.single())
        }

        for (count in 1..2) {
            layOutTwice()
            assertEquals(count, opened.size)
            assertTrue(isReleased(opened.last()))
        }
    }

    @Test
    fun setsShareAFontAfterAnEarlierSourceOfItIsGone() {
        val file = testFontFile("latin.ttf")
        val sources = mutableListOf(FontSource.file(file))

        fun loadFirst() = WeakReference(LoadedFont.load(sources.single()).faces.single().androidFont, released)
        assertTrue(isReleased(loadFirst()))
        val font = LoadedFont.load(FontSource.file(file))

        fun removeFirst() = WeakReference(sources.removeAt(0), released)
        assertTrue(isReleased(removeFirst()))

        assertSame(font.faces.single(), LoadedFont.load(FontSource.file(file)).faces.single())
    }

    /** Reads the queue instead of [reference], which would return the object and keep it in the frame of this function. */
    private fun isReleased(reference: WeakReference<*>): Boolean {
        repeat(100) {
            System.gc()
            System.runFinalization()
            if (released.remove(20) === reference) return true
        }
        return false
    }

    @Test
    fun threadsShareTheFontOfASource() {
        val source = FontSource.file(testFontFile("no-dash.ttf"))
        val start = CountDownLatch(1)
        val executor = Executors.newFixedThreadPool(8)
        val fonts =
            List(8) {
                executor.submit<LoadedFont> {
                    start.await()
                    LoadedFont.load(source)
                }
            }
        start.countDown()

        assertEquals(1, fonts.map { it.get().faces.single() }.distinct().size)
        executor.shutdown()
    }

    /** The library reads the fonts in memory that Android frees with the last reference to them. */
    @Test
    fun threadsUseFontsThatNothingElseRefersTo() {
        val text =
            buildDocument {
                repeat(40) {
                    paragraph {
                        ruby("山川", "あか")
                        text("A「山」、川".repeat(20))
                    }
                }
            }

        fun use(source: FontSource): List<Any> {
            val layout = LoadedFont.load(source).layOut(text, options, frame)
            val bitmap = Bitmap.createBitmap(200, 200, Bitmap.Config.ARGB_8888)
            DocumentPainter(Color.BLACK).draw(Canvas(bitmap), layout, layout.linesOf(0))
            val pixels = IntArray(200 * 200).also { bitmap.getPixels(it, 0, 200, 0, 0, 200, 200) }
            val rects = layout.rects(PositionRange(TextPosition.Start, text.end)).map { it.rect }
            return listOf(layout.lines.map { it.range }, rects, layout.hitTest(1, 50f, 50f)!!.position, pixels.toList())
        }

        val expected = use(FontSource.of(testFont()))
        val executor = Executors.newFixedThreadPool(4)
        val uses =
            List(4) { thread ->
                val file = testFontFile("complete.ttf")
                executor.submit<Boolean> {
                    (0 until 12).all {
                        use(if (thread % 2 == 0) FontSource.file(file) else FontSource.of(testFont())) == expected
                    }
                }
            }
        while (!uses.all { it.isDone }) {
            System.gc()
            System.runFinalization()
        }

        assertTrue(uses.all { it.get() })
        executor.shutdown()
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
    fun theScaleOfTheLatinFontIsPositiveAndLeavesFinitePositions() {
        val body = FontSource.of(testFont())
        for (scale in listOf(0f, Float.NaN, Float.MAX_VALUE)) {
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
        assertFails(Reason.TooLarge) { callNative(this) { throw FfiException.TooLarge() } }
    }

    @Test
    fun aPanicIsAnInternalFailure() {
        val layout = loadTestFont().layOut(document, options, frame)
        val empty = ByteBuffer.allocateDirect(0)

        assertFails(Reason.Internal) { callNative(layout) { layout.native.copyGlyphs(99u, empty, empty, empty) } }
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
        val panicking = DocumentLayout(document, layout.font, options, frame, null, native, emptyList())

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
