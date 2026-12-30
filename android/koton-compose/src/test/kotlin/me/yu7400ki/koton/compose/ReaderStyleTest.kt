package me.yu7400ki.koton.compose

import androidx.compose.ui.unit.sp
import me.yu7400ki.koton.LineAdjustment
import me.yu7400ki.koton.NotePlacement
import me.yu7400ki.koton.TextAlignment
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test

class ReaderStyleTest {
    private val changed =
        listOf(
            ReaderStyle(mode = ReaderMode.HorizontalPages),
            ReaderStyle(fontSize = 21.sp),
            ReaderStyle(lineHeightRatio = 2f),
            ReaderStyle(alignment = TextAlignment.Start),
            ReaderStyle(lineAdjustment = LineAdjustment.ShrinkFirst),
            ReaderStyle(hangingPunctuation = false),
            ReaderStyle(notePlacement = NotePlacement.PageEnd),
            ReaderStyle(noteScale = 0.7f),
            ReaderStyle(noteIndent = 1f)
        )

    @Test
    fun stylesWithEqualValuesAreEqual() {
        assertEquals(ReaderStyle.Default, ReaderStyle())
        assertEquals(ReaderStyle.Default.hashCode(), ReaderStyle().hashCode())
        for (style in changed) assertNotEquals(ReaderStyle.Default, style)
        assertEquals(changed.size, changed.distinct().size)
    }

    @Test
    fun aCopyChangesOnlyTheGivenValues() {
        for (style in changed) assertEquals(style, style.copy())
        val style = ReaderStyle(ReaderMode.HorizontalScroll, 30.sp, 1.5f)
        assertEquals(ReaderStyle(ReaderMode.VerticalPages, 30.sp, 1.5f), style.copy(mode = ReaderMode.VerticalPages))
        assertEquals(ReaderStyle(ReaderMode.HorizontalScroll, 12.sp, 1.5f), style.copy(fontSize = 12.sp))
        assertEquals(ReaderStyle(ReaderMode.HorizontalScroll, 30.sp, 2f), style.copy(lineHeightRatio = 2f))
        assertEquals(changed[3], ReaderStyle().copy(alignment = TextAlignment.Start))
        assertEquals(changed[4], ReaderStyle().copy(lineAdjustment = LineAdjustment.ShrinkFirst))
        assertEquals(changed[5], ReaderStyle().copy(hangingPunctuation = false))
        assertEquals(changed[6], ReaderStyle().copy(notePlacement = NotePlacement.PageEnd))
        assertEquals(changed[7], ReaderStyle().copy(noteScale = 0.7f))
        assertEquals(changed[8], ReaderStyle().copy(noteIndent = 1f))
    }
}
