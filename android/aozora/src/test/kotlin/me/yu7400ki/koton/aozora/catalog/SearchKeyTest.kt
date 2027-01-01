package me.yu7400ki.koton.aozora.catalog

import org.junit.Assert.assertEquals
import org.junit.Test

class SearchKeyTest {
    @Test
    fun formsOfOneWordHaveOneKey() {
        assertSameKey("トロッコ", "トロツコ", "とろっこ", "ﾄﾛｯｺ")
        assertSameKey("龍之介", "竜之介")
        assertSameKey("宮澤", "宮沢")
        assertSameKey("富嶽", "富岳")
        assertSameKey("濹東", "墨東")
        assertSameKey("徳冨", "徳富")
        assertSameKey("八ヶ岳", "八ケ嶽", "八け岳")
        assertSameKey("こゝろ", "こころ")
        assertSameKey("人々", "人人")
        assertSameKey("國々", "国国")
        assertSameKey("ゐろり", "いろり")
        assertSameKey("Ｄ坂", "d坂")
        assertSameKey("ドグラ・マグラ", "どぐら　まぐら")
    }

    @Test
    fun keepsTheVoicingMarks() {
        assertEquals("がっき".replace('っ', 'つ'), searchKey("ガッキ"))
    }

    @Test
    fun keepsCharactersOutsideTheBasicPlane() {
        assertEquals("𠮟る", searchKey("「𠮟る」"))
    }

    @Test
    fun orderIgnoresTheVoicingMarks() {
        assertEquals("かつき", sortKey("ガッキ"))
        assertEquals("うえにすにしす", sortKey("「ヴェニスに死す」".replace("死", "し")))
    }

    private fun assertSameKey(vararg texts: String) {
        assertEquals(texts.joinToString(), 1, texts.map(::searchKey).distinct().size)
    }
}
