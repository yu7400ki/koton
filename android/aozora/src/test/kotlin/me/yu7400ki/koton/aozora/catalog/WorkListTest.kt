package me.yu7400ki.koton.aozora.catalog

import org.junit.Assert.assertEquals
import org.junit.Test

class WorkListTest {
    private val old = "旧字旧仮名"
    private val catalog =
        catalogOf(
            ListRow("1", "あ", "あ", SOSEKI),
            ListRow("2", "い", "い", SOSEKI, orthography = old),
            ListRow("3", "捕物控", "う", SOSEKI, subtitle = "1 一"),
            ListRow("4", "捕物控", "う", SOSEKI, subtitle = "2 二"),
            ListRow("5", "捕物控", "う", SOSEKI, subtitle = "2 二", orthography = old),
            ListRow("6", "旧捕物控", "え", SOSEKI, subtitle = "1 一", orthography = old),
            ListRow("7", "旧捕物控", "え", SOSEKI, subtitle = "2 二", orthography = old),
            ListRow("8", "お", "お", SOSEKI, classification = ""),
            ListRow("9", "か", "か", SOSEKI, classification = "NDC 911")
        )

    @Test
    fun showsASeriesInOneRow() {
        val list = catalog.filter(catalog.works, modernOnly = false)
        assertEquals(listOf("1", "2", "捕物控", "旧捕物控", "8", "9"), list.rows.map { it.id })
        assertEquals(8, list.rows.workCount)
        assertEquals(emptyList<WorkRow>(), list.otherOrthography)
    }

    @Test
    fun showsWorksThatStandAlone() {
        val list = catalog.filter(catalog.works, modernOnly = false) { it.id == "4" }
        assertEquals(listOf("1", "2", "捕物控", "4", "旧捕物控", "8", "9"), list.rows.map { it.id })
    }

    @Test
    fun showsEditionsOfOneNumberAsWorks() {
        val list = catalog.filter(listOf("4", "5").map { catalog.work(it)!! }, modernOnly = false)
        assertEquals(listOf("4", "5"), list.rows.map { it.id })
    }

    @Test
    fun countsTheWorksInOtherCharacters() {
        val list = catalog.filter(catalog.works, modernOnly = true)
        assertEquals(listOf("1", "捕物控", "8", "9"), list.rows.map { it.id })
        // The old edition of 捕物控 is behind the row of the series.
        assertEquals(listOf("2", "旧捕物控"), list.otherOrthography.map { it.id })
        assertEquals(3, list.otherOrthography.workCount)
    }

    @Test
    fun countsTheWorksWithoutAGenre() {
        val list = catalog.filter(catalog.works, modernOnly = true, genre = Genre.Poetry)
        assertEquals(listOf("9"), list.rows.map { it.id })
        assertEquals(listOf("8"), list.withoutGenre.map { it.id })
        assertEquals(emptyList<WorkRow>(), list.otherOrthography)
        assertEquals(
            listOf("2", "旧捕物控"),
            catalog.filter(catalog.works, true, Genre.Fiction).otherOrthography.map {
                it.id
            }
        )
        assertEquals(emptyList<WorkRow>(), catalog.filter(catalog.works, true, Genre.None).withoutGenre)
    }
}
