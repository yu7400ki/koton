package me.yu7400ki.koton.aozora.library

import me.yu7400ki.koton.TextPosition
import org.junit.Assert.assertEquals
import org.junit.Test

class PlaceTest {
    private val old = TextVersion("2020-01-01", 1)
    private val new = TextVersion("2020-01-01", 2)

    /** Returns the position in [blocks] of the place at [position] in [from]. */
    private fun move(from: List<String>, position: TextPosition, blocks: List<String>) =
        BookText(new, blocks).find(BookText(old, from).placeAt(position)).position

    @Test
    fun describesAPlace() {
        val text = BookText(old, listOf("あ".repeat(10), "", "い".repeat(90)))
        assertEquals(Place(TextPosition(2, 5), old, "い".repeat(32), 0.15), text.placeAt(TextPosition(2, 5)))
        assertEquals("い", text.placeAt(TextPosition(2, 89)).quote)
        assertEquals(Place(TextPosition(2, 90), old, "", 1.0), text.placeAt(TextPosition(2, 90)))
        assertEquals("あ".repeat(10) + "い".repeat(22), text.placeAt(TextPosition(0, 0)).quote)
    }

    @Test
    fun doesNotCutACharacterInTwo() {
        val quote = BookText(old, listOf("あ".repeat(31) + "𠮟る")).placeAt(TextPosition(0, 0)).quote
        assertEquals("あ".repeat(31), quote)
    }

    @Test
    fun aPlaceOfTheSameVersionStays() {
        val place = Place(TextPosition(0, 1), old, "別の文", 0.9)
        assertEquals(place, BookText(old, listOf("本文。別の文")).find(place))
    }

    @Test
    fun takesTheNearestOfEqualTexts() {
        val refrain = "雨ニモマケズ".repeat(6)
        val poem = List(9) { if (it % 2 == 0) refrain else "第${it}連".repeat(9) }
        for (block in listOf(0, 2, 4, 6, 8)) {
            assertEquals(TextPosition(block + 1, 0), move(poem, TextPosition(block, 0), listOf("序") + poem))
        }
    }

    @Test
    fun goesToTheFractionWithoutTheText() {
        val blocks = List(10) { "$it".repeat(40) }
        assertEquals(TextPosition(5, 0), move(listOf("あ".repeat(100)), TextPosition(0, 50), blocks))
        assertEquals(TextPosition(9, 40), move(listOf("あ"), TextPosition(0, 1), blocks))
        assertEquals(TextPosition(0, 0), move(emptyList(), TextPosition(0, 0), blocks))
        assertEquals(TextPosition(0, 0), move(blocks, TextPosition(3, 0), emptyList()))
    }

    @Test
    fun findsTheTextWhenTheParagraphsAreDividedInAnotherWay() {
        val sentence = "吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。何でも薄暗い所で泣いていた。"
        val parts = listOf("序", sentence.take(8), sentence.drop(8))
        assertEquals(TextPosition(2, 0), move(listOf(sentence), TextPosition(0, 8), parts))
        assertEquals(TextPosition(0, 9), move(parts, TextPosition(2, 0), listOf("序$sentence")))
    }
}
