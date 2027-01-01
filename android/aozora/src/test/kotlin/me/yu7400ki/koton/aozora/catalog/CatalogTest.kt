package me.yu7400ki.koton.aozora.catalog

import org.junit.Assert.assertEquals
import org.junit.Test

class CatalogTest {
    private val ogai = ListPerson("1", "森", "鴎外", "もり", "おうがい", "1862-02-17", "1922-07-09")
    private val rintaro = ListPerson("2", "森", "林太郎", "もり", "りんたろう", "1862-02-17", "1922-07-09")
    private val unknown = ListPerson("3", "甲", "乙", "こう", "おつ")
    private val other = ListPerson("4", "丙", "丁", "へい", "てい")

    @Test
    fun namesOfOnePersonAreOneCredit() {
        val catalog =
            catalogOf(
                ListRow("1", "舞姫", "まいひめ", ogai),
                ListRow("1", "舞姫", "まいひめ", rintaro),
                ListRow("2", "雁", "がん", ogai),
                ListRow("3", "共著", "きょうちょ", unknown),
                ListRow("3", "共著", "きょうちょ", other),
                ListRow("4", "翻訳", "ほんやく", rintaro, TRANSLATOR),
                ListRow("4", "翻訳", "ほんやく", ogai, TRANSLATOR),
                ListRow("4", "翻訳", "ほんやく", unknown),
                ListRow("5", "自訳", "じやく", rintaro),
                ListRow("5", "自訳", "じやく", ogai, TRANSLATOR)
            )

        fun credits(id: String) = catalog.creditsOf(catalog.work(id)!!).map { it.person.name to it.role }
        assertEquals(listOf("森鴎外" to AUTHOR), credits("1"))
        assertEquals(listOf("甲乙" to AUTHOR, "丙丁" to AUTHOR), credits("3"))
        assertEquals(listOf("甲乙" to AUTHOR, "森鴎外" to TRANSLATOR), credits("4"))
        assertEquals(listOf("森林太郎" to AUTHOR, "森鴎外" to TRANSLATOR), credits("5"))
    }

    @Test
    fun spacesOnlyNamesFromOtherLanguages() {
        val kafka = ListPerson("1", "カフカ", "フランツ", "カフカ", "フランツ")
        assertEquals("カフカ フランツ", catalogOf(ListRow("1", "変身", "へんしん", kafka)).people.single().name)
    }

    @Test
    fun findsEditionsByTheReading() {
        val catalog =
            catalogOf(
                ListRow("1", "赤い蝋燭と人魚", "あかいろうそくとにんぎょ", SOSEKI),
                ListRow("2", "赤いろうそくと人魚", "あかいろうそくとにんぎょ", SOSEKI),
                ListRow("3", "赤いろうそくと人魚", "あかいろうそくとにんぎょ", RYUNOSUKE),
                ListRow("4", "赤いろうそくと人魚", "あかいろうそくとにんぎょ", SOSEKI, subtitle = "続"),
                ListRow("2", "赤いろうそくと人魚", "あかいろうそくとにんぎょ", other)
            )
        assertEquals(listOf("2"), catalog.sameTitle(catalog.work("1")!!).map { it.id })
        assertEquals(emptyList<String>(), catalog.sameTitle(catalog.work("3")!!).map { it.id })
    }

    @Test
    fun findsEditionsOfAnInstallmentByTheNumber() {
        val catalog =
            catalogOf(
                installment("1", "001 金色の処女", "001 こんじきのおとめ"),
                installment("2", "００１　金色の処女", "001 きんいろのしょじょ", "旧字旧仮名"),
                installment("3", "002 振袖源太", "001 こんじきのおとめ")
            )
        assertEquals(listOf("2"), catalog.sameTitle(catalog.work("1")!!).map { it.id })
    }

    @Test
    fun seriesHasOneWorkForEachNumber() {
        val catalog =
            catalogOf(
                installment("1", "010 十", "010"),
                installment("2", "002 二", "002 あ", "旧字旧仮名"),
                installment("3", "002 二", "002 い"),
                installment("4", "001 一", "001", "旧字旧仮名"),
                ListRow("5", "捕物控", "とりものひかえ", RYUNOSUKE, subtitle = "003 序"),
                ListRow("6", "捕物控", "とりものひかえ", SOSEKI, subtitle = "あとがき"),
                ListRow("7", "一話だけ", "いちわだけ", SOSEKI, subtitle = "001 一")
            )
        val series = catalog.series("捕物控")!!
        assertEquals(listOf("4", "3", "5", "1"), series.installments.map { it.id })
        assertEquals("夏目漱石", series.author?.name)
        assertEquals(null, catalog.series(catalog.work("6")!!))
        assertEquals(null, catalog.series("一話だけ"))
    }

    @Test
    fun theNextWorkIsTheNextOneWithAText() {
        val catalog =
            catalogOf(
                installment("1", "001 一", "001"),
                installment("2", "002 二", "002", hasText = false),
                installment("3", "003 三", "003", hasText = false),
                installment("4", "003 三", "003", "旧字旧仮名"),
                installment("5", "004 四", "004", "旧字旧仮名"),
                installment("6", "004 四", "004"),
                installment("7", "005 五", "005", hasText = false)
            )

        fun next(id: String) = catalog.nextOf(catalog.work(id)!!)?.id
        assertEquals("4", next("1"))
        assertEquals("4", next("2"))
        assertEquals("6", next("3"))
        assertEquals("5", next("4"))
        assertEquals(null, next("6"))
    }

    @Test
    fun genresFollowTheNumbers() {
        assertEquals(setOf(Genre.Fiction), Genre.of("NDC 913"))
        assertEquals(setOf(Genre.Fiction, Genre.Children, Genre.Foreign), Genre.of("NDC K933"))
        assertEquals(setOf(Genre.Fiction, Genre.Foreign), Genre.of("NDC 923"))
        assertEquals(setOf(Genre.Essays), Genre.of("NDC 914"))
        assertEquals(setOf(Genre.Essays), Genre.of("NDC 910"))
        for (form in 0..9) assertEquals(setOf(Genre.Essays), Genre.of("NDC 90$form"))
        assertEquals(setOf(Genre.Drama, Genre.Foreign), Genre.of("NDC 932"))
        assertEquals(setOf(Genre.Diaries), Genre.of("NDC 916"))
        assertEquals(setOf(Genre.Poetry, Genre.Society), Genre.of("NDC 911 380"))
        assertEquals(setOf(Genre.Science), Genre.of("NDC 596"))
        assertEquals(setOf(Genre.General), Genre.of("NDC 810"))
        assertEquals(setOf(Genre.None), Genre.of(""))
        assertEquals(setOf(Genre.None), Genre.of("NDC "))
    }

    private fun installment(
        id: String,
        subtitle: String,
        reading: String,
        orthography: String = "新字新仮名",
        hasText: Boolean = true
    ) = ListRow(
        id,
        "捕物控",
        "とりものひかえ",
        SOSEKI,
        subtitle = subtitle,
        subtitleReading = reading,
        orthography = orthography,
        textUrl = if (hasText) "https://www.aozora.gr.jp/${id}_ruby_1.zip" else ""
    )
}
