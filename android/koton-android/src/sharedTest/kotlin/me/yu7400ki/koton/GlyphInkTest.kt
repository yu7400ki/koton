package me.yu7400ki.koton

import androidx.test.ext.junit.runners.AndroidJUnit4
import java.util.concurrent.Callable
import java.util.concurrent.Executors
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class GlyphInkTest {
    @Test
    fun knowsWhereTheInkOfAGlyphStarts() {
        val font = loadTestFont()
        val id = font.idsOf("山").single()

        // Each glyph has ink from 5 to 95 % of its width, and from 7 % below the baseline to 83 % above it.
        assertEquals(0.05f, font.faces.single().ink.leftOf(id), 1f / 256)
        assertEquals(-0.83f, font.faces.single().ink.topOf(id), 1f / 256)
    }

    @Test
    fun threadsThatMeasureAtOnceGetTheSameValues() {
        val text = "山川「」、。Aa12あ"
        val expected = loadTestFont().let { font -> font.idsOf(text).map { font.faces.single().ink.leftOf(it) to font.faces.single().ink.topOf(it) } }
        val threads = Executors.newFixedThreadPool(4)
        try {
            repeat(20) {
                val font = loadTestFont()
                val task = Callable { font.idsOf(text).map { font.faces.single().ink.leftOf(it) to font.faces.single().ink.topOf(it) } }
                assertTrue(threads.invokeAll(List(8) { task }).all { it.get() == expected })
            }
        } finally {
            threads.shutdown()
        }
    }

    private fun LoadedFont.idsOf(text: String): List<Int> {
        val document = buildDocument { paragraph(text) }
        val frame = LayoutFrame.grid(WritingMode.HorizontalTb, 40, 2)
        return layOut(document, LayoutOptions(40f), frame).drawing.runs.flatMap { it.glyphs.ids.asList() }
    }
}
