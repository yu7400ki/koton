package me.yu7400ki.koton.aozora.reader

import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class BookPartsTest {
    private val document =
        buildDocument {
            paragraph { text("「はい。」と答えた。雨が降っていた。") }
            paragraph { text("") }
            image("a.png", 10f, 10f, "山の絵")
            paragraph { text("山は高く、川は長く、どこまでも続いていて終わりが見えない。") }
        }

    private fun excerpt(block: Int, offset: Int) = document.excerptAt(TextPosition(block, offset))

    @Test
    fun startsAnExcerptWithTheSentence() {
        assertEquals("雨が降っていた。", excerpt(0, 12))
        assertEquals("雨が降っていた。", excerpt(0, 10))
        assertEquals("と答えた。雨が降っていた。", excerpt(0, 6))
        assertEquals("「はい。」と答えた。雨が降っていた。", excerpt(0, 0))
    }

    @Test
    fun startsAnExcerptInALongSentenceAtThePlace() {
        assertEquals(0, "山は高く、川は長く、どこまでも続いていて終わりが見えない。".indexOf(excerpt(3, 20)))
        assertEquals("わりが見えない。", excerpt(3, 21))
    }

    @Test
    fun describesTheNextImageInPlaceOfText() {
        assertEquals("山の絵", excerpt(1, 0))
        assertEquals("山の絵", excerpt(2, 0))
    }

    @Test
    fun findsLettersOfAnyWidthAndCase() {
        val letters = buildDocument { paragraph { text("友人のＫと、もう一人のＫである。") } }
        for (query in listOf("k", "Ｋ", "ｋ")) {
            assertEquals(listOf(3, 11), letters.search(query).map { it.start.offset })
        }
    }

    @Test
    fun findsEveryPlaceWithItsSentence() {
        val found = document.search("は")
        assertEquals(listOf(0 to 1, 3 to 1, 3 to 6), found.map { it.start.block to it.start.offset })
        val context = document.contextOf(document.search("降って").single())
        assertEquals("雨が降っていた。", context.text)
        assertEquals("降って", context.text.substring(context.match))
        assertEquals(0, document.search(" ").size)
    }
}
