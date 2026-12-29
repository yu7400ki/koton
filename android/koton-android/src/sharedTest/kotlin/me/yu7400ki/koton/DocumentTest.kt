package me.yu7400ki.koton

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

        assertEquals(listOf(TextRun(0, 5, null, null)), runs)
        assertEquals(emptyList<TextRun>(), runsOf { text("") })
    }

    @Test
    fun eachDecoratedTextIsARun() {
        val mark = EmphasisMark.Standard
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
                TextRun(0, 1, null, null),
                TextRun(1, 2, Ruby("に"), null),
                TextRun(2, 3, Ruby("に"), null),
                TextRun(3, 3, null, mark),
                TextRun(3, 4, null, mark),
                TextRun(4, 5, null, mark),
                TextRun(5, 5, Ruby("ろく"), null),
                TextRun(5, 6, null, null),
            )
        assertEquals(expected, runs)
    }

    @Test
    fun aDecorationReachesWhatTheBlockAppends() {
        val mark = EmphasisMark.Standard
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
                TextRun(0, 1, null, mark),
                TextRun(1, 2, Ruby("に"), mark),
                TextRun(2, 3, null, mark),
                TextRun(3, 4, null, mark),
                TextRun(4, 5, null, mark),
                TextRun(5, 6, null, null),
            )
        assertEquals(expected, runs)
    }

    @Test
    fun aSurrogatePairInTwoCallsHasTheDecorationOfTheFirst() {
        val (high, low) = "𠮷".map { it.toString() }
        val mark = EmphasisMark.Standard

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
                TextRun(0, 3, null, null),
                TextRun(3, 6, null, mark),
                TextRun(6, 6, Ruby("に"), null),
                TextRun(6, 6, Ruby("は"), null),
                TextRun(6, 7, null, null),
            ),
            divided,
        )

        val onlyHalf =
            runsOf {
                ruby(high, "に")
                text(low)
                emphasis("一")
            }
        assertEquals(listOf(TextRun(0, 2, Ruby("に"), null), TextRun(2, 3, null, mark)), onlyHalf)
    }

    @Test
    fun aDecorationEndsWithAnExceptionOfItsBlock() {
        val runs =
            runsOf {
                assertThrows(IllegalStateException::class.java) {
                    decorated(emphasis = EmphasisMark.Standard) { error("a defect of the app") }
                }
                text("一")
            }

        assertEquals(listOf(TextRun(0, 1, null, null)), runs)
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
                image("a", 1f, 1f)
            }
        val expected =
            buildDocument {
                image("a", 3f, 4f, "絵")
                image("b")
                image("a", 3f, 4f)
            }

        val resized = document.withImageSize("a", 3f, 4f)

        assertEquals(expected, resized)
        assertNotEquals(document, resized)
        assertEquals(document.contentKey, resized.contentKey)
        assertEquals(document, document.withImageSize("c", 3f, 4f))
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
                buildDocument { paragraph { decorated(EmphasisMark.Standard) { ruby("一二", "に") } } },
                buildDocument {
                    paragraph {
                        emphasis("一")
                        emphasis("二")
                    }
                },
                buildDocument { paragraph("\uD842") },
                buildDocument { paragraph("\uDFB7") },
                buildDocument { paragraph("?") },
                buildDocument { image("a") },
                buildDocument { image("a", description = "") },
                buildDocument { image("a", description = "a") },
                buildDocument { image("aa") },
            )

        assertEquals(documents.size, documents.map { it.contentKey }.toSet().size)
        for (document in documents) {
            assertTrue(document.contentKey, Regex("[0-9a-f]{64}").matches(document.contentKey))
            assertEquals(document.contentKey, Document(document.blocks).contentKey)
        }
    }

    private fun runsOf(build: ParagraphBuilder.() -> Unit): List<TextRun> =
        (buildDocument { paragraph(build) }.blocks.single() as Block.Paragraph).runs
}
