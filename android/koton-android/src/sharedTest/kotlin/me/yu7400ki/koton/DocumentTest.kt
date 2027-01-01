package me.yu7400ki.koton

import android.os.Bundle
import android.os.Parcel
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.json.JSONArray
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class DocumentTest {
    private val sample =
        buildDocument {
            paragraph("山𠮷\r\n川")
            image("a", 10f, 20f, "絵")
            paragraph("")
            pageBreak()
            paragraph("終わり")
        }

    @Test
    fun plainTextMakesOneParagraphOfEachLine() {
        val cases = JSONArray(testTable("plain-text.json")).objects()

        assertTrue(cases.isNotEmpty())
        for (case in cases) {
            val text = case.getString("text")
            val expected = case.getJSONArray("paragraphs").let { list -> List(list.length()) { list.getString(it) } }
            assertEquals(text, buildDocument { expected.forEach(::paragraph) }, Document.fromPlainText(text))
        }
    }

    @Test
    fun theBuilderReturnsTheIndexOfEachBlock() {
        buildDocument {
            assertEquals(0, paragraph("一"))
            assertEquals(1, image("a"))
            assertEquals(2, pageBreak())
            assertEquals(3, paragraph { text("二") })
        }
    }

    @Test
    fun plainTextIsOneRun() {
        val runs =
            runsOf {
                text("一")
                text("")
                text("二")
                ruby("三", "")
                decorated { text("四") }
                decorated { decorated { decorated {} } }
                text("五")
            }

        assertEquals(listOf(run(0, 5)), runs)
        assertEquals(emptyList<TextRun>(), runsOf { text("") })
    }

    @Test
    fun eachDecoratedTextIsARun() {
        val mark = Emphasis.Standard
        val runs =
            runsOf {
                text("一")
                ruby("二", "に")
                ruby("三", "に")
                emphasis("")
                emphasis("四")
                emphasis("五")
                ruby("", "ろく")
                text("七")
            }

        val expected =
            listOf(
                run(0, 1),
                run(1, 2, ruby("に")),
                run(2, 3, ruby("に")),
                run(3, 3, emphasis = mark),
                run(3, 4, emphasis = mark),
                run(4, 5, emphasis = mark),
                run(5, 5, ruby("ろく")),
                run(5, 6),
            )
        assertEquals(expected, runs)
    }

    @Test
    fun aDecorationReachesWhatTheBlockAppends() {
        val mark = Emphasis.Standard
        val runs =
            runsOf {
                decorated(emphasis = mark) {
                    text("一")
                    ruby("二", "に")
                    decorated { text("三") }
                    decorated(emphasis = mark) { text("四") }
                    text("五")
                }
                text("六")
            }

        val expected =
            listOf(
                run(0, 1, emphasis = mark),
                run(1, 2, ruby("に"), mark),
                run(2, 3, emphasis = mark),
                run(3, 4, emphasis = mark),
                run(4, 5, emphasis = mark),
                run(5, 6),
            )
        assertEquals(expected, runs)
    }

    @Test
    fun theDecorationInsideComesFirstAndTheOthersStay() {
        val mark = Emphasis.Standard
        val runs =
            runsOf {
                decorated(orientation = TextOrientation.Upright) {
                    text("一")
                    decorated(emphasis = mark) {
                        ruby("二", "に")
                        decorated(orientation = TextOrientation.Sideways) { text("三") }
                        decorated { text("四") }
                    }
                    emphasis("五")
                    decorated(emphasis = mark, orientation = TextOrientation.Sideways) { text("六") }
                    text("七")
                }
                text("八")
            }

        val expected =
            listOf(
                run(0, 1, orientation = TextOrientation.Upright),
                run(1, 2, ruby("に"), mark, TextOrientation.Upright),
                run(2, 3, emphasis = mark, orientation = TextOrientation.Sideways),
                run(3, 4, emphasis = mark, orientation = TextOrientation.Upright),
                run(4, 5, emphasis = mark, orientation = TextOrientation.Upright),
                run(5, 6, emphasis = mark, orientation = TextOrientation.Sideways),
                run(6, 7, orientation = TextOrientation.Upright),
                run(7, 8),
            )
        assertEquals(expected, runs)
    }

    @Test
    fun aSurrogatePairInTwoCallsHasTheDecorationOfTheFirst() {
        val (high, low) = "𠮷".map { it.toString() }
        val mark = Emphasis.Standard

        val divided =
            runsOf {
                text("一$high")
                emphasis("${low}二$high")
                ruby("", "に")
                ruby(low, "は")
                text("三")
            }
        assertEquals(
            listOf(
                run(0, 3),
                run(3, 6, emphasis = mark),
                run(6, 6, ruby("に")),
                run(6, 6, ruby("は")),
                run(6, 7),
            ),
            divided,
        )

        val onlyHalf =
            runsOf {
                ruby(high, "に")
                text(low)
                emphasis("一")
            }
        assertEquals(listOf(run(0, 2, ruby("に")), run(2, 3, emphasis = mark)), onlyHalf)
    }

    @Test
    fun aDecorationEndsWithAnExceptionOfItsBlock() {
        val runs =
            runsOf {
                assertThrows(IllegalStateException::class.java) {
                    decorated(emphasis = Emphasis.Standard) { error("a defect of the app") }
                }
                text("一")
            }

        assertEquals(listOf(run(0, 1)), runs)
    }

    @Test
    fun theEndIsAfterTheLastCharacter() {
        assertEquals(TextPosition(4, 3), sample.end)
        assertEquals(TextPosition(1, 0), Document(sample.blocks.take(2)).end)
        assertEquals(TextPosition(3, 0), Document(sample.blocks.take(4)).end)
        assertEquals(TextPosition.Start, Document(emptyList()).end)
    }

    @Test
    fun aPositionOutsideTheTextStandsForTheNearestOne() {
        val cases =
            listOf(
                TextPosition(0, -1) to TextPosition(0, 0),
                TextPosition(0, Int.MIN_VALUE) to TextPosition(0, 0),
                TextPosition(0, 2) to TextPosition(0, 1),
                TextPosition(0, 4) to TextPosition(0, 3),
                TextPosition(0, 5) to TextPosition(0, 5),
                TextPosition(0, 7) to TextPosition(0, 6),
                TextPosition(1, 3) to TextPosition(1, 0),
                TextPosition(2, 1) to TextPosition(2, 0),
                TextPosition(3, 1) to TextPosition(3, 0),
                TextPosition(5, 0) to sample.end,
                TextPosition(-1, 0) to sample.end,
                TextPosition(Int.MAX_VALUE, Int.MAX_VALUE) to sample.end,
            )

        for ((position, expected) in cases) {
            assertEquals("$position", expected, sample.resolve(position))
            assertEquals("$position", sample.blocks[expected.block], sample.blockAt(position))
        }
        assertNull(Document(emptyList()).blockAt(TextPosition.Start))
    }

    @Test
    fun aPositionInANoteStandsForTheNearestOneInIt() {
        val document =
            buildDocument {
                paragraph("山")
                note("川𠮷")
                note {}
                note { image("a") }
            }
        val cases =
            listOf(
                TextPosition(0, 2, 0) to TextPosition(0, 1, 0),
                TextPosition(0, 9, 0) to TextPosition(0, 3, 0),
                TextPosition(0, -1, 0) to TextPosition(0, 0, 0),
                TextPosition(1, 0, 0) to TextPosition(0, 3, 0),
                TextPosition(4, 4, 1) to TextPosition(0, 0, 1),
                TextPosition(0, 1, 2) to TextPosition(0, 0, 2),
                TextPosition(0, 0, 3) to document.end,
                TextPosition(0, 0, -1) to document.end,
            )

        for ((position, expected) in cases) {
            assertEquals("$position", expected, document.resolve(position))
            val blocks = document.blocksOf(expected.note)
            assertEquals("$position", blocks.getOrNull(expected.block), document.blockAt(position))
        }
        assertEquals("川𠮷", document.text(PositionRange(TextPosition(0, 0, 0), TextPosition(9, 0, 0))))
        assertEquals("", document.text(PositionRange(TextPosition.Start, TextPosition(0, 3, 0))))
    }

    @Test
    fun thePositionsOfTheBodyAreBeforeThoseOfTheNotes() {
        val positions =
            listOf(TextPosition(0, 1), TextPosition(1, 0), TextPosition(0, 0, 0), TextPosition(0, 1, 0), TextPosition(0, 0, 1))

        assertEquals(positions, positions.shuffled().sorted())
        assertEquals(positions.size, positions.toSet().size)
        val (inBody, _, inFirst, laterInFirst, inSecond) = positions
        for ((a, b) in listOf(inBody to inFirst, laterInFirst to inSecond)) {
            for (range in listOf(PositionRange(a, b), PositionRange(b, a))) {
                assertEquals(a to a, range.start to range.end)
            }
        }
        assertEquals(laterInFirst, PositionRange(laterInFirst, inFirst).end)
    }

    @Test
    fun aMarkIsBesideTheCharactersBeforeIt() {
        val (high, low) = "𠮷".map { it.toString() }
        val document =
            buildDocument {
                paragraph {
                    assertEquals(0, this@buildDocument.note("一"))
                    noteMark("1", 0)
                    text("山")
                    noteMark("", 7)
                    text("川$high")
                    noteMark("2", 0)
                    text(low)
                    superscript { noteMark("3", 1) }
                }
                assertEquals(1, note { paragraph("二") })
            }
        val paragraph = document.blocks.single() as Block.Paragraph

        assertEquals("山川𠮷", paragraph.text)
        assertEquals(listOf(run(0, 4)), paragraph.runs)
        val marks = listOf(NoteMark(0, "1", 0), NoteMark(1, "", 7), NoteMark(4, "2", 0), NoteMark(4, "3", 1))
        assertEquals(marks, paragraph.noteMarks)
        assertEquals(listOf("一", "二"), document.notes.map { (it.blocks.single() as Block.Paragraph).text })
    }

    @Test
    fun aPartAtTheEndOfTheLineStartsAfterTheCharactersBeforeIt() {
        val (high, low) = "𠮷".map { it.toString() }
        fun paragraph(indent: Float) = buildDocument {
            paragraph {
                alignEnd()
                text("山$high")
                alignEnd(indent)
                text(low)
                superscript {
                    text("2")
                    alignEnd(0.5f)
                }
            }
        }.blocks.single() as Block.Paragraph

        assertEquals("山𠮷2", paragraph(1f).text)
        assertEquals(listOf(EndAlignment(0, 0f), EndAlignment(3, 1f), EndAlignment(4, 0.5f)), paragraph(1f).endAlignments)
        assertEquals(paragraph(1f), paragraph(1f))
        assertNotEquals(paragraph(1f), paragraph(2f))
    }

    @Test
    fun scriptsAndImagesReachWhatTheBlockAppends() {
        val (one, two) = List(2) { Block.Image("$it", 3f, 4f) }
        val runs =
            runsOf {
                superscript("1")
                decorated(images = mapOf("川" to one)) {
                    text("2")
                    image("川", two)
                    superscript { subscript { text("3") } }
                    decorated(images = emptyMap()) { subscript("4") }
                }
                text("5")
            }

        assertEquals(
            listOf(ScriptPosition.Superscript, null, null, ScriptPosition.Subscript, ScriptPosition.Subscript, null),
            runs.map { it.scriptPosition },
        )
        val ofOne = mapOf("川" to one)
        assertEquals(listOf(emptyMap(), ofOne, mapOf("川" to two), ofOne, emptyMap(), emptyMap()), runs.map { it.images })
    }

    @Test
    fun aNoteWithinTheLineIsPartOfTheText() {
        val document =
            buildDocument {
                paragraph {
                    text("山")
                    warichu("（川")
                    decorated(scale = 2f) {
                        warichu {
                            ruby("山", "やま")
                            superscript("2")
                            warichu("）")
                        }
                    }
                    text("川")
                }
            }
        val paragraph = document.blocks.single() as Block.Paragraph
        val runs = paragraph.runs

        assertEquals("山（川山2）川", paragraph.text)
        assertEquals(listOf(false, true, true, true, true, false), runs.map { it.isWarichu })
        assertEquals(listOf(1f, 1f, 2f, 2f, 2f, 1f), runs.map { it.scale })
        assertEquals(listOf(null, null, "やま", null, null, null), runs.map { it.ruby?.text })
        assertEquals(ScriptPosition.Superscript, runs.single { it.scriptPosition != null }.scriptPosition)
    }

    @Test
    fun aPositionInTheTextOfAnImageStandsForItsStart() {
        val image = Block.Image("a")
        val high = "𠮷".take(1)
        val document =
            buildDocument {
                paragraph {
                    decorated(images = mapOf("川" to image, "川川" to image, high to image, "" to image)) {
                        text("𠮷川川川")
                    }
                    image("山\r", image)
                    text("\n川川")
                }
            }

        val starts = (0..10).map { document.resolve(TextPosition(0, it)).offset }
        assertEquals(listOf(0, 0, 2, 2, 4, 5, 5, 7, 8, 9, 10), starts)
    }

    @Test
    fun theTextOfARangeHasALineForEachParagraph() {
        fun text(
            a: TextPosition,
            b: TextPosition,
        ) = sample.text(PositionRange(a, b))

        assertEquals("山𠮷\r\n川\n\n終わり", text(TextPosition.Start, sample.end))
        assertEquals("山𠮷\r\n川\n\n終わり", text(TextPosition.Start, TextPosition(-1, 0)))
        assertEquals("𠮷", text(TextPosition(0, 2), TextPosition(0, 4)))
        assertEquals("\n終", text(TextPosition(1, 0), TextPosition(4, 1)))
        assertEquals("", text(TextPosition(1, 0), TextPosition(1, 0)))
        assertEquals("", text(TextPosition(4, 2), TextPosition(4, 2)))
        assertEquals("", Document(emptyList()).text(PositionRange(TextPosition.Start, TextPosition(3, 3))))
    }

    @Test
    @Suppress("DEPRECATION") // The functions with a class are those of API level 33.
    fun aBundleKeepsPositionsAndRanges() {
        val positions = listOf(TextPosition.Start, TextPosition(3, 7), TextPosition(1, 2, note = 0), TextPosition(4, -1, 5))
        val ranges = positions.flatMap { start -> positions.map { PositionRange(start, it) } }
        val saved = Bundle()
        saved.putParcelableArrayList("positions", ArrayList(positions))
        saved.putParcelableArrayList("ranges", ArrayList(ranges))
        saved.putInt("after", 9)

        val bytes = Parcel.obtain().run {
            writeBundle(saved)
            marshall().also { recycle() }
        }
        val restored = Parcel.obtain().run {
            unmarshall(bytes, 0, bytes.size)
            setDataPosition(0)
            checkNotNull(readBundle(TextPosition::class.java.classLoader)).also { it.size() }.also { recycle() }
        }

        assertEquals(positions, restored.getParcelableArrayList<TextPosition>("positions"))
        assertEquals(ranges, restored.getParcelableArrayList<PositionRange>("ranges"))
        assertEquals(9, restored.getInt("after"))
    }

    @Test
    fun aRangeHasItsPositionsInOrder() {
        val (first, second) = TextPosition(1, 5) to TextPosition(2, 0)

        assertEquals(PositionRange(first, second), PositionRange(second, first))
        assertEquals(first, PositionRange(second, first).start)
        assertTrue(PositionRange(first, first).isEmpty)
        assertNotEquals(PositionRange(first, first), PositionRange(first, second))
    }

    @Test
    fun theSizeOfAnImageDoesNotChangeTheKeyOfTheContent() {
        val document =
            buildDocument {
                image("a", description = "絵")
                image("b")
                image("a", 1f, 1f, spansColumns = true)
            }
        val expected =
            buildDocument {
                image("a", 3f, 4f, "絵")
                image("b")
                image("a", 3f, 4f, spansColumns = true)
            }

        val resized = document.withImageSize("a", 3f, 4f)

        assertEquals(expected, resized)
        assertNotEquals(document, resized)
        assertEquals(document.contentKey, resized.contentKey)
        assertEquals(document, document.withImageSize("c", 3f, 4f))
    }

    @Test
    fun imagesInTextAndInNotesGetTheirSize() {
        fun document(width: Float?, height: Float?) =
            buildDocument {
                val images = mapOf("山" to Block.Image("a", width, height, "絵"), "川" to Block.Image("b"))
                paragraph {
                    decorated(images = images) { ruby("山川", "やまかわ") }
                    noteMark("1", 0)
                    runInHeading(2)
                    alignEnd(1f)
                    text("川")
                }
                note {
                    image("a", width, height)
                    caption(Caption.OfPrevious) { image("川", Block.Image("a", width, height)) }
                }
                table(headerColumns = 1, scale = 1f, rules = TableRules.Grid) {
                    headerRow("山", "川")
                    row { cell { image("川", Block.Image("a", width, height)) } }
                }
            }

        val resized = document(null, null).withImageSize("a", 3f, 4f)

        assertEquals(document(3f, 4f), resized)
        assertNotEquals(document(null, null), resized)
        assertEquals(document(null, null).contentKey, resized.contentKey)
    }

    @Test
    fun theOrderOfTheImagesOfATextIsNotAPartOfTheContent() {
        val images = listOf("山" to Block.Image("a"), "川" to Block.Image("b"))
        val (first, second) =
            listOf(images, images.reversed()).map {
                buildDocument { paragraph { decorated(images = it.toMap()) { text("山川") } } }
            }

        assertEquals(first, second)
        assertEquals(first.hashCode(), second.hashCode())
        assertEquals(first.contentKey, second.contentKey)
    }

    @Test
    fun differentContentsHaveDifferentKeys() {
        val documents =
            listOf(
                Document(emptyList()),
                buildDocument { paragraph("") },
                buildDocument { pageBreak() },
                buildDocument { paragraph("一二") },
                buildDocument {
                    paragraph("一")
                    paragraph("二")
                },
                buildDocument { paragraph { ruby("一二", "に") } },
                buildDocument { paragraph { ruby("一二", "は") } },
                buildDocument { paragraph { emphasis("一二") } },
                buildDocument { paragraph { decorated(emphasis = Emphasis.Standard) { ruby("一二", "に") } } },
                buildDocument { paragraph { decorated(orientation = TextOrientation.Upright) { text("一二") } } },
                buildDocument { paragraph { decorated(orientation = TextOrientation.Sideways) { text("一二") } } },
                buildDocument {
                    paragraph {
                        emphasis("一")
                        emphasis("二")
                    }
                },
                buildDocument {
                    paragraph {
                        text("一")
                        alignEnd()
                        text("二")
                    }
                },
                buildDocument {
                    paragraph {
                        text("一")
                        alignEnd(1f)
                        text("二")
                    }
                },
                buildDocument {
                    paragraph {
                        text("一二")
                        alignEnd()
                    }
                },
                buildDocument { paragraph("\uD842") },
                buildDocument { paragraph("\uDFB7") },
                buildDocument { paragraph("?") },
                buildDocument { image("a") },
                buildDocument { image("a", description = "") },
                buildDocument { image("a", description = "a") },
                buildDocument { image("aa") },
                buildDocument { image("a", spansColumns = true) },
                buildDocument { note("一二") },
                buildDocument { note {} },
                buildDocument {
                    note {}
                    note {}
                },
                buildDocument {
                    note("一")
                    note("二")
                },
                buildDocument {
                    note {
                        paragraph("一")
                        paragraph("二")
                    }
                },
                buildDocument {
                    paragraph("一")
                    note("二")
                },
            )

        assertEquals(documents.size, documents.map { it.contentKey }.toSet().size)
        for (document in documents) {
            assertTrue(document.contentKey, Regex("[0-9a-f]{64}").matches(document.contentKey))
            assertEquals(document.contentKey, Document(document.blocks, document.notes).contentKey)
        }
    }

    @Test
    fun everyValueOfAParagraphIsAPartOfItsContent() {
        fun document(build: BlocksBuilder.() -> Unit) = buildDocument(build)

        fun decorated(
            font: String? = null,
            scale: Float? = null,
            emphasis: Emphasis? = null,
            underline: Underline? = null,
            orientation: TextOrientation? = null,
        ) = document { paragraph { decorated(font, scale, emphasis, underline, orientation) { text("山川") } } }

        val formats =
            listOf(
                ParagraphFormat(font = "bold"),
                ParagraphFormat(scale = 2f),
                ParagraphFormat(lineHeightRatio = 2f),
                ParagraphFormat(lineSpan = 2),
                ParagraphFormat(indent = 2f),
                ParagraphFormat(endIndent = 2f),
                ParagraphFormat(firstIndent = 2f),
                ParagraphFormat(restIndent = 2f),
                ParagraphFormat(isCutIn = true),
                ParagraphFormat(spansColumns = true),
                ParagraphFormat(linesBefore = 2),
                ParagraphFormat(linesAfter = 2),
            ) + TextAlignment.entries.map { ParagraphFormat(alignment = it) }
        val documents =
            formats.map { document { paragraph("山川", it) } } +
                Emphasis.entries.map { decorated(emphasis = it) } +
                Caption.entries.map { document { caption(it, "山川") } } +
                TextOrientation.entries.map { decorated(orientation = it) } +
                listOf(
                    document { paragraph("山川") },
                    decorated(font = "bold"),
                    decorated(font = "gothic"),
                    decorated(scale = 2f),
                    decorated(underline = Underline.Solid),
                    document { paragraph { superscript("山川") } },
                    document { paragraph { subscript("山川") } },
                    document { paragraph { warichu("山川") } },
                    document { paragraph { image("山川", Block.Image("a")) } },
                    document { paragraph { image("山川", Block.Image("b")) } },
                    document { paragraph { image("山川", Block.Image("a", description = "絵")) } },
                    document { paragraph { decorated(images = mapOf("山" to Block.Image("a"))) { text("山川") } } },
                    documentWithMark("1", 0),
                    documentWithMark("2", 0),
                    documentWithMark("1", 1),
                    document {
                        paragraph {
                            noteMark("1", 0)
                            text("山川")
                        }
                    },
                    document { paragraph { ruby("山川", "やまかわ") } },
                    document { paragraph { ruby("山" to "やま", "川" to "かわ") } },
                    document { paragraph { ruby("山" to "やまか", "川" to "わ") } },
                    document { heading(1, "山川") },
                    document { heading(2, "山川") },
                    document {
                        paragraph {
                            text("山")
                            runInHeading(1)
                            text("川")
                        }
                    },
                )

        assertEquals(documents.size, documents.toSet().size)
        // The content is the same one in all formats.
        assertEquals(documents.size - formats.size, documents.map { it.contentKey }.toSet().size)
        for ((format, other) in formats.zip(formats.drop(1))) {
            assertNotEquals(format, other)
        }
        assertEquals(ParagraphFormat.Default, ParagraphFormat())
        assertEquals(ParagraphFormat.Default.hashCode(), ParagraphFormat().hashCode())
    }

    @Test
    fun aTableHasItsDefaultValues() {
        val build: TableBuilder.() -> Unit = { row("山", "川") }
        val document = buildDocument { table(build = build) }
        val alignments = listOf(TextAlignment.Start, TextAlignment.Start)

        val table = document.blocks.single() as Block.Table
        assertEquals(listOf(0, alignments, 0.8f), table.run { listOf(headerColumns, this.alignments, scale) })
        assertEquals(TableRules.Rows to false, table.run { rules to spansColumns })
        assertEquals(buildDocument { table(0, alignments, 0.8f, TableRules.Rows, false, build) }, document)
    }

    @Test
    fun cellsWithEqualValuesAreEqual() {
        fun cell(rows: List<List<String>>, row: Int, column: Int): TableCell {
            val document = buildDocument { table { rows.forEach { row(*it.toTypedArray()) } } }
            return checkNotNull((document.blocks.single() as Block.Table).cell(row, column))
        }
        val rows = listOf(listOf("", "山"), listOf("山", ""))
        val cell = cell(rows, 0, 1)

        assertEquals(cell, cell(rows, 0, 1))
        assertEquals(cell.hashCode(), cell(rows, 0, 1).hashCode())
        val paragraph = cell.paragraph
        val others =
            listOf(
                TableCell(1, 1, cell.start, cell.end, paragraph),
                TableCell(0, 0, cell.start, cell.end, paragraph),
                TableCell(0, 1, cell.start + 1, cell.end, paragraph),
                TableCell(0, 1, cell.start, cell.end + 1, paragraph),
                TableCell(0, 1, cell.start, cell.end, Block.Paragraph.Empty),
            )
        for (other in others) {
            assertNotEquals(cell, other)
        }
        assertEquals(cell, TableCell(0, 1, cell.start, cell.end, paragraph))
    }

    @Test
    fun theTextOfATableHasTheCellsInOrder() {
        val document =
            buildDocument {
                table(headerColumns = 9, alignments = listOf(TextAlignment.End)) {
                    row("一", "二\n三")
                    headerRow("あ")
                    row("四", "", "五")
                    headerRow("い", "う")
                }
            }
        val table = document.blocks.single() as Block.Table

        assertEquals("あ\t\t\nい\tう\t\n一\t二\n三\t\n四\t\t五", table.text)
        assertEquals(listOf(4, 3, 2, 3), listOf(table.rowCount, table.columnCount, table.headerRows, table.headerColumns))
        assertEquals(listOf(TextAlignment.End, TextAlignment.Start, TextAlignment.Start), table.alignments)
        val cells = (0 until 4).map { row -> (0 until 3).map { checkNotNull(table.cell(row, it)) } }
        assertEquals(
            listOf(listOf("あ", "", ""), listOf("い", "う", ""), listOf("一", "二\n三", ""), listOf("四", "", "五")),
            cells.map { row -> row.map { it.paragraph.text } },
        )
        for (cell in cells.flatten()) {
            assertEquals(cell.paragraph.text, table.text.substring(cell.start, cell.end))
            for (offset in cell.start..cell.end) {
                assertEquals(cell.row to cell.column, table.cellAt(offset)?.run { row to column })
            }
        }
        assertEquals(0 to 0, table.cellAt(-1)?.run { row to column })
        assertEquals(3 to 2, table.cellAt(Int.MAX_VALUE)?.run { row to column })
        for ((row, column) in listOf(-1 to 0, 0 to -1, 4 to 0, 0 to 3)) {
            assertNull(table.cell(row, column))
        }
        assertEquals(TextPosition(0, table.text.length), document.end)
    }

    @Test
    fun aTableCanHaveNoCells() {
        for ((rowCount, build) in listOf<Pair<Int, TableBuilder.() -> Unit>>(
            0 to {},
            2 to {
                row()
                headerRow()
            },
        )) {
            val document = buildDocument { table(headerColumns = 2, build = build) }
            val table = document.blocks.single() as Block.Table

            assertEquals(listOf(rowCount, 0, 0), listOf(table.rowCount, table.columnCount, table.headerColumns))
            assertEquals("", table.text)
            assertNull(table.cellAt(0))
            assertEquals(TextPosition.Start, document.resolve(TextPosition(0, 3)))
        }
    }

    @Test
    fun aPositionInACellStandsForTheStartOfItsCharacter() {
        val document =
            buildDocument {
                table {
                    row {
                        cell("山\r")
                        cell { image("川川", Block.Image("a")) }
                    }
                    row("𠮷", "\r\n")
                }
            }

        assertEquals("山\r\t川川\n𠮷\t\r\n", document.text(PositionRange(TextPosition.Start, document.end)))
        assertEquals(
            listOf(0, 1, 2, 3, 3, 5, 6, 6, 8, 9, 9, 11, 11),
            (0..12).map { document.resolve(TextPosition(0, it)).offset },
        )
    }

    @Test
    fun aCopiedCellWithASeparatorIsInQuotes() {
        val document =
            buildDocument {
                paragraph("前\"")
                table {
                    row("一\n二", "a\tb")
                    row("\"三\"", "四")
                }
                image("a")
                paragraph("後")
            }

        fun copy(
            start: Int,
            end: Int,
        ) = document.textForCopy(PositionRange(TextPosition(1, start), TextPosition(1, end)))

        assertEquals("前\"\n\"一\n二\"\t\"a\tb\"\n\"\"\"三\"\"\"\t四\n後", document.textForCopy(PositionRange(TextPosition.Start, document.end)))
        // The parts of the cells at both ends.
        assertEquals("二\ta", copy(2, 5))
        assertEquals("\"\n二\"\ta", copy(1, 5))
        assertEquals("\t\"a\tb\"\n\"\"\"三\"\"\"\t四", copy(3, 13))
        assertEquals("二\t", copy(2, 4))
        val withReturn = buildDocument { table { row("山\r川", "山") } }
        assertEquals("\"山\r川\"\t山", withReturn.textForCopy(PositionRange(TextPosition.Start, withReturn.end)))
        // One cell is as it is.
        assertEquals("一\n二", copy(0, 3))
        assertEquals("\"三\"", copy(8, 11))
        val text = PositionRange(TextPosition.Start, TextPosition(0, 2))
        assertEquals(document.text(text), document.textForCopy(text))
    }

    @Test
    fun everyValueOfATableIsAPartOfItsContent() {
        fun document(
            headerColumns: Int = 0,
            alignments: List<TextAlignment> = emptyList(),
            scale: Float = 0.8f,
            rules: TableRules = TableRules.Rows,
            spansColumns: Boolean = false,
            build: TableBuilder.() -> Unit = {
                row("一", "二", "三")
                row("四", "五", "六")
            },
        ) = buildDocument { table(headerColumns, alignments, scale, rules, spansColumns, build) }

        val documents =
            listOf(
                document(),
                document(headerColumns = 1),
                document(alignments = listOf(TextAlignment.End)),
                document(scale = 1f),
                document(rules = TableRules.None),
                document(rules = TableRules.Grid),
                document(spansColumns = true),
                document {
                    headerRow("一", "二", "三")
                    row("四", "五", "六")
                },
                document {
                    row("一", "二")
                    row("三", "四")
                    row("五", "六")
                },
                document {},
                document { row() },
                document { headerRow() },
                buildDocument { paragraph("一\t二\t三\n四\t五\t六") },
            )

        assertEquals(documents.size, documents.toSet().size)
        assertEquals(documents.size, documents.map { it.contentKey }.toSet().size)
        val same =
            document(headerColumns = 0, alignments = List(5) { TextAlignment.Start }) {
                row("一", "二", "三")
                row {
                    cell("四")
                    cell { text("五") }
                    cell("六")
                }
            }
        val indented =
            document {
                row("一", "二", "三")
                row {
                    cell("四")
                    cell("五", ParagraphFormat(indent = 1f))
                    cell("六")
                }
            }
        assertNotEquals(documents.first(), indented)
        assertEquals(documents.first().contentKey, indented.contentKey)
        assertEquals(documents.first(), same)
        assertEquals(documents.first().hashCode(), same.hashCode())
        assertEquals(documents.first().contentKey, same.contentKey)
        // Cells that a row does not have are empty ones.
        assertEquals(
            document { row("一", "") },
            document {
                row("一", "")
            },
        )
        assertEquals(
            document {
                row("一", "二")
                row("三", "")
            },
            document {
                row("一", "二")
                row("三")
            },
        )
        assertEquals(document(headerColumns = 3), document(headerColumns = 9))
    }

    private fun documentWithMark(
        text: String,
        note: Int,
    ) = buildDocument {
        paragraph {
            text("山川")
            noteMark(text, note)
        }
    }

    @Test
    fun aBlockHasTheHeadingTheCaptionAndTheFormatOfItsFunction() {
        val format = ParagraphFormat(scale = 1.5f)
        val document =
            buildDocument {
                assertEquals(0, heading(2, "山川", format))
                assertEquals(1, heading(0) { ruby("山", "やま") })
                assertEquals(2, caption(Caption.OfNext, "川", format))
                assertEquals(3, caption(Caption.OfPrevious) { runInHeading(1) })
                assertEquals(4, paragraph("終"))
                assertEquals(5, heading(1, ""))
            }
        val paragraphs = document.blocks.map { it as Block.Paragraph }

        assertEquals(listOf(Heading(2, 0, 2), Heading(1, 0, 1), null, null, null, null), paragraphs.map { it.heading })
        assertEquals(listOf(null, null, Caption.OfNext, Caption.OfPrevious, null, null), paragraphs.map { it.caption })
        val default = ParagraphFormat.Default
        assertEquals(listOf(format, default, format, default, default, default), paragraphs.map { it.format })
        assertEquals(listOf(run(0, 1, ruby("やま"))), paragraphs[1].runs)
    }

    @Test
    fun aHeadingInAParagraphIsTheTextBeforeIt() {
        val (high, low) = "𠮷".map { it.toString() }
        val paragraph =
            buildDocument {
                paragraph {
                    text("山")
                    runInHeading(1)
                    text(high)
                    runInHeading(2)
                    text("${low}川")
                    text("山")
                }
            }.blocks.single() as Block.Paragraph

        assertEquals(Heading(2, 0, 3), paragraph.heading)
        assertEquals(listOf(run(0, 1), run(1, 3), run(3, 5)), paragraph.runs)
    }

    @Test
    fun scalesAndUnderlinesReachWhatTheBlockAppends() {
        val runs =
            runsOf {
                decorated(scale = 2f, underline = Underline.Solid) {
                    ruby("山", "やま")
                    decorated(scale = 0.5f, emphasis = Emphasis.Fisheye) { text("川") }
                    decorated(scale = 1f) { text("終") }
                }
            }

        val line = Underline.Solid
        val expected =
            listOf(
                Decoration(scale = 2f, ruby = ruby("やま"), underline = line),
                Decoration(scale = 0.5f, emphasis = Emphasis.Fisheye, underline = line),
                Decoration(scale = 1f, underline = line),
            )
        assertEquals(expected.mapIndexed { index, decoration -> TextRun(index, index + 1, decoration) }, runs)
    }

    @Test
    fun theNameOfAFontReachesWhatTheBlockAppends() {
        val runs =
            runsOf {
                decorated(font = "bold", scale = 2f) {
                    text("山")
                    decorated(font = "gothic") { ruby("川", "かわ") }
                    decorated(underline = Underline.Solid) { text("海") }
                }
                text("終")
            }

        assertEquals(listOf("bold", "gothic", "bold", null), runs.map { it.font })
        assertEquals(listOf(2f, 2f, 2f, 1f), runs.map { it.scale })
    }

    @Test
    fun aWordHasTheRubyOfEachPart() {
        val run = runsOf { ruby("取" to "と", "り" to "", "扱" to "あつか", "い" to "") }.single()
        val ruby = checkNotNull(run.ruby)

        assertEquals(0 to 4, run.start to run.end)
        assertEquals("とあつか", ruby.text)
        assertEquals(listOf("取", "り", "扱", "い"), ruby.parts.map { it.base })
        assertEquals(listOf(0 to 1, 1 to 1, 1 to 4, 4 to 4), ruby.parts.map { it.start to it.end })
        assertEquals(emptyList<RubyPart>(), runsOf { ruby("取", "と") }.single().ruby?.parts)
    }

    @Test
    fun aRubyWithoutABaseBelongsToThePartBeforeIt() {
        val cases =
            listOf<Pair<Array<Pair<String, String>>, Ruby?>>(
                arrayOf<Pair<String, String>>() to null,
                arrayOf("山" to "", "川" to "") to null,
                arrayOf("山" to "やま") to ruby("やま"),
                arrayOf("山" to "や", "" to "ま") to ruby("やま"),
                arrayOf("" to "や", "山" to "ま") to ruby("やま"),
                arrayOf("山" to "や", "" to "ま", "川" to "かわ") to Ruby.of(listOf("山" to "やま", "川" to "かわ")),
                arrayOf("" to "や", "山" to "ま", "川" to "かわ") to Ruby.of(listOf("山" to "やま", "川" to "かわ")),
            )
        for ((parts, expected) in cases) {
            val runs = runsOf { ruby(*parts) }
            assertEquals(expected, runs.singleOrNull()?.ruby)
        }
    }

    @Test
    fun aSurrogatePairInTwoPartsBelongsToTheFirst() {
        val (high, low) = "𠮷".map { it.toString() }

        val inOneWord = runsOf { ruby("山$high" to "やま", "${low}川" to "かわ") }.single()
        assertEquals(listOf("山𠮷", "川"), inOneWord.ruby?.parts?.map { it.base })

        val acrossCalls =
            runsOf {
                text("山$high")
                ruby("${low}川" to "かわ", "山$high" to "やま")
                text("${low}終")
            }
        assertEquals(listOf(0 to 3, 3 to 7, 7 to 8), acrossCalls.map { it.start to it.end })
        assertEquals(listOf("川", "山𠮷"), acrossCalls[1].ruby?.parts?.map { it.base })

        val onlyHalf =
            runsOf {
                text(high)
                ruby(low to "に", "川" to "かわ")
            }
        assertEquals(ruby("にかわ"), onlyHalf[1].ruby)
    }

    @Test
    fun theTextIsWithoutRubies() {
        val plain = buildDocument { paragraph("東京の川") }
        val withRubies =
            buildDocument {
                paragraph {
                    ruby("東" to "とう", "京" to "きょう")
                    text("の川")
                }
            }

        val all = PositionRange(TextPosition.Start, plain.end)
        assertEquals(plain.end, withRubies.end)
        assertEquals(plain.text(all), withRubies.text(all))
        val part = PositionRange(TextPosition(0, 1), TextPosition(0, 3))
        assertEquals("京の", withRubies.text(part))
    }

    private fun ruby(text: String): Ruby? = Ruby.of(listOf("" to text))

    private fun run(
        start: Int,
        end: Int,
        ruby: Ruby? = null,
        emphasis: Emphasis? = null,
        orientation: TextOrientation? = null,
    ) = TextRun(start, end, Decoration(ruby = ruby, emphasis = emphasis, orientation = orientation))

    private fun runsOf(build: ParagraphBuilder.() -> Unit): List<TextRun> =
        (buildDocument { paragraph(build = build) }.blocks.single() as Block.Paragraph).runs
}
