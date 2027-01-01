package me.yu7400ki.koton.aozora.text

import me.yu7400ki.koton.Block
import org.junit.Assert.assertEquals
import org.junit.Test

class CharactersTest {
    private fun textOf(line: String) = describe(line).single()

    @Test
    fun findsCharactersByTheirNumbers() {
        assertEquals("挘", textOf("※［＃「てへん＋劣」、第3水準1-84-77］"))
        assertEquals("人〻", textOf("人※［＃二の字点、1-2-22］"))
        assertEquals("呭", textOf("※［＃「口＋世」、U+546D、12-3］"))
        assertEquals("呭", textOf("※［＃「口＋世」、U+546D、21-16-1］"))
        assertEquals("𩸽", textOf("※［＃「魚＋花」、U+29E3D、22-1］"))
        assertEquals("《山》※", textOf("※［＃始め二重山括弧、1-1-52］山※［＃終わり二重山括弧、1-1-53］※［＃米印、1-2-8］"))
    }

    @Test
    fun findsCharactersByTheirDescriptions() {
        assertEquals("え", textOf("※［＃変体仮名え、20-1］"))
        assertEquals("ヹ", textOf("※［＃濁点付き片仮名ヱ、20-1］"))
        assertEquals("が", textOf("※［＃濁点付き平仮名か、20-1］"))
        assertEquals("か゚".length, textOf("※［＃半濁点付き平仮名か、20-1］").length)
        assertEquals("！！！", textOf("※［＃感嘆符三つ、21-4］"))
    }

    @Test
    fun describesACharacterThatUnicodeDoesNotHave() {
        val document = read("甲※［＃「土へん＋竒」、15-6］《おつ》丙※［＃「口＋（甲／乙）」、上巻-3］").document
        assertEquals(listOf("甲〓《おつ》(＊0)丙〓(＊1)"), document.describe())
        assertEquals(
            listOf("〓　「土へん＋竒」", "〓　「口＋（甲／乙）」"),
            document.notes.map { note -> (note.blocks.single() as Block.Paragraph).text }
        )
    }

    @Test
    fun readsLettersWithAccents() {
        assertEquals("彼は café と München と ça va", textOf("彼は 〔cafe'〕 と 〔Mu:nchen〕 と 〔c,a va〕"))
        assertEquals("grüne Bäume《もり》", textOf("〔gru:ne Ba:ume〕《もり》"))
        assertEquals("〔普通の括弧〕と〔it〕", textOf("〔普通の括弧〕と〔it〕"))
        assertEquals("e'の外", textOf("e'の外"))
    }

    @Test
    fun readsMarksThatRepeatCharacters() {
        assertEquals("いろ〳〵、しみ〴〵", textOf("いろ／＼、しみ／″＼"))
    }

    @Test
    fun keepsBracketsWithoutAPair() {
        assertEquals("※［＃閉じない", textOf("※［＃閉じない"))
        assertEquals("［＃閉じない", textOf("［＃閉じない"))
        assertEquals("甲｜乙", textOf("甲｜乙"))
        assertEquals("甲《乙", textOf("甲《乙"))
        assertEquals("《甲》乙", textOf("《甲》乙"))
    }

    @Test
    fun readsNumbers() {
        val numbers = mapOf("3" to 3, "１２" to 12, "一" to 1, "十" to 10, "十二" to 12, "二十" to 20, "三十五" to 35)
        assertEquals(numbers, numbers.mapValues { (text, _) -> numberOf(text) })
        assertEquals(null, numberOf(""))
        assertEquals(null, numberOf("甲"))
    }
}
