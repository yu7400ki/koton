package me.yu7400ki.koton

import java.nio.ByteBuffer
import java.nio.ByteOrder
import androidx.test.ext.junit.runners.AndroidJUnit4
import me.yu7400ki.koton.ffi.FfiLineAdjustment
import me.yu7400ki.koton.ffi.FfiAlignment
import me.yu7400ki.koton.ffi.FfiBlock
import me.yu7400ki.koton.ffi.FfiCaption
import me.yu7400ki.koton.ffi.FfiDocument
import me.yu7400ki.koton.ffi.FfiEmphasis
import me.yu7400ki.koton.ffi.FfiFont
import me.yu7400ki.koton.ffi.FfiFonts
import me.yu7400ki.koton.ffi.FfiFrame
import me.yu7400ki.koton.ffi.FfiLayout
import me.yu7400ki.koton.ffi.FfiNotePlacement
import me.yu7400ki.koton.ffi.FfiParagraph
import me.yu7400ki.koton.ffi.FfiParagraphFormat
import me.yu7400ki.koton.ffi.FfiPart
import me.yu7400ki.koton.ffi.FfiRun
import me.yu7400ki.koton.ffi.FfiScriptPosition
import me.yu7400ki.koton.ffi.FfiSubstitution
import me.yu7400ki.koton.ffi.FfiTableRules
import me.yu7400ki.koton.ffi.FfiTextOrientation
import me.yu7400ki.koton.ffi.FfiUnderline
import me.yu7400ki.koton.ffi.FfiWritingMode
import me.yu7400ki.koton.ffi.InternalException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class BindingsTest {
    private val layout by lazy {
        val run = FfiRun("一一一", null, 1f, null, false, emptyList(), null, null, null, emptyList())
        val format = FfiParagraphFormat(null, 1f, null, null, 0f, 0f, 0f, 0f, null, false, false, 0u, 0u)
        val block = FfiBlock.Paragraph(FfiParagraph(listOf(run), emptyList(), emptyList(), null, null, format))
        val frame = FfiFrame.Grid(FfiWritingMode.HORIZONTAL_TB, 2, 1, 1, 0f)
        val options = LayoutOptions(20f).toFfi()
        val font = FfiFont(data, 0u, emptyList())
        val fonts = FfiFonts(font, null, null, emptyList(), emptyList())
        FfiLayout(FfiDocument(listOf(block), emptyList()), FfiPart.Whole, fonts, options, frame)
    }

    @Test
    fun copiesGlyphsIntoTheBuffers() {
        val run = layout.lists().runs.single()
        val count = run.glyphCount.toInt()
        val ids = direct(count * 4)
        val positions = direct(count * 8)
        val lineStarts = direct((layout.lists().lines.size + 1) * 4)

        layout.copyGlyphs(0u, ids, positions, lineStarts)

        assertEquals(3, count)
        assertTrue((0 until count).all { ids.getInt(it * 4) > 0 })
        assertEquals(listOf(0, 2, 3), (0..2).map { lineStarts.getInt(it * 4) })
    }

    @Test
    fun aDefectOfTheCallerIsAnInternalException() {
        assertThrows(InternalException::class.java) {
            layout.copyGlyphs(9u, direct(0), direct(0), direct(0))
        }
        assertThrows(InternalException::class.java) {
            layout.copyGlyphs(0u, direct(4), direct(8), direct(8))
        }
    }

    @Test
    fun theValuesHaveTheNamesOfThoseOfRust() {
        assertSameNames(FfiWritingMode.entries, WritingMode.entries, WritingMode::toFfi)
        assertSameNames(FfiAlignment.entries, TextAlignment.entries, TextAlignment::toFfi)
        assertSameNames(FfiLineAdjustment.entries, LineAdjustment.entries, LineAdjustment::toFfi)
        assertSameNames(FfiNotePlacement.entries, NotePlacement.entries, NotePlacement::toFfi)
        assertSameNames(FfiScriptPosition.entries, ScriptPosition.entries, ScriptPosition::toFfi)
        assertSameNames(FfiTextOrientation.entries, TextOrientation.entries, TextOrientation::toFfi)
        assertSameNames(FfiEmphasis.entries, Emphasis.entries, Emphasis::toFfi)
        assertSameNames(FfiUnderline.entries, Underline.entries, Underline::toFfi)
        assertSameNames(FfiTableRules.entries, TableRules.entries, TableRules::toFfi)
        assertSameNames(FfiCaption.entries, Caption.entries, Caption::toFfi)
        assertSameNames(FontSubstitution.entries, FfiSubstitution.entries, FfiSubstitution::toPublic)
    }

    @Test
    fun aTableCrossesWithItsValues() {
        val document =
            buildDocument {
                table(
                    headerColumns = 1,
                    alignments = listOf(TextAlignment.End),
                    scale = 0.5f,
                    rules = TableRules.Grid,
                    spansColumns = true,
                ) {
                    row("三", "四")
                    headerRow("一", "二")
                    row("五")
                }
            }

        val table = (ConvertedDocument(document).native.blocks.single() as FfiBlock.Table).table

        val textsOf = { rows: List<List<FfiParagraph>> -> rows.map { row -> row.map { cell -> cell.runs.joinToString("") { it.text } } } }
        assertEquals(listOf(listOf("一", "二")), textsOf(table.headerRows))
        assertEquals(listOf(listOf("三", "四"), listOf("五", "")), textsOf(table.rows))
        assertEquals(1u, table.headerColumns)
        assertEquals(listOf(FfiAlignment.END, FfiAlignment.START), table.alignments)
        assertEquals(0.5f, table.scale)
        assertEquals(FfiTableRules.GRID, table.rules)
        assertTrue(table.spansColumns)
    }

    @Test
    fun theColumnsCrossWithTheirValues() {
        val pages = LayoutFrame.page(WritingMode.VerticalRl, 10f, 20f)
        val grid = LayoutFrame.grid(WritingMode.HorizontalTb, 3, 4)
        val mode = FfiWritingMode.VERTICAL_RL
        assertEquals(FfiFrame.Page(mode, 10f, 20f, 1, 0f), pages.toFfi())
        assertEquals(FfiFrame.Page(mode, 10f, 20f, 3, 0.5f), pages.withColumns(3, 0.5f).toFfi())
        assertEquals(FfiFrame.Grid(FfiWritingMode.HORIZONTAL_TB, 3, 4, 2, 2f), grid.withColumns(2).toFfi())
        val image = Block.Image("a", 1f, 2f, spansColumns = true)
        val document =
            buildDocument {
                image("a", 1f, 2f, spansColumns = true)
                paragraph(ParagraphFormat(spansColumns = true)) { image("山", image) }
                paragraph("山", ParagraphFormat(isCutIn = true))
            }

        val blocks = ConvertedDocument(document).native.blocks

        assertTrue((blocks[0] as FfiBlock.Image).image.spansColumns)
        val (across, cutIn) = blocks.drop(1).map { (it as FfiBlock.Paragraph).paragraph }
        assertEquals(true to false, across.format.run { spansColumns to isCutIn })
        assertEquals(false to true, cutIn.format.run { spansColumns to isCutIn })
        assertTrue(across.runs.single().images.single().image.spansColumns)
    }

    /** Asserts that [convert] turns [values] into [converted], which have the same names in another case. */
    private fun <T : Enum<T>, R : Enum<R>> assertSameNames(
        converted: List<R>,
        values: List<T>,
        convert: (T) -> R,
    ) {
        assertEquals(converted, values.map(convert))
        assertEquals(converted.map { it.plainName() }, values.map { it.plainName() })
    }

    private fun Enum<*>.plainName() = name.replace("_", "").lowercase()

    private fun direct(size: Int): ByteBuffer = ByteBuffer.allocateDirect(size).order(ByteOrder.nativeOrder())

    private companion object {
        /** The font reads it in place. */
        val data = testFontData("complete.ttf").toDirectBuffer()
    }
}
