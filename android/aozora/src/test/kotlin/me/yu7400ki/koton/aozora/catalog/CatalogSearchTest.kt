package me.yu7400ki.koton.aozora.catalog

import org.junit.Assert.assertEquals
import org.junit.Test

class CatalogSearchTest {
    private val hearn = ListPerson("000258", "小泉", "八雲", "こいずみ", "やくも")
    private val translator = ListPerson("000001", "森田", "草平", "もりた", "そうへい")

    @Test
    fun findsTitlesBeforeOtherMatches() {
        val catalog =
            catalogOf(
                ListRow("1", "『こころ』予告", "『こころ』よこく", SOSEKI),
                ListRow("2", "こころ", "こころ", SOSEKI),
                ListRow("3", "こころの旅", "こころのたび", SOSEKI),
                ListRow("4", "心持ち", "こころもち", SOSEKI),
                ListRow("5", "あのこころ", "あのこころ", SOSEKI),
                ListRow("6", "無関係", "むかんけい", SOSEKI)
            )
        assertEquals(listOf("こころ", "こころの旅", "『こころ』予告", "心持ち", "あのこころ"), catalog.titles("こころ"))
    }

    @Test
    fun findsTheExactTitleFirst() {
        val catalog = catalogOf(ListRow("1", "東京", "とうきょう", SOSEKI), ListRow("2", "東", "ひがし", SOSEKI))
        assertEquals(listOf("東", "東京"), catalog.titles("東"))
    }

    @Test
    fun putsTheModernEditionFirst() {
        val catalog =
            catalogOf(
                ListRow("1", "こころ", "こころ", SOSEKI, orthography = "旧字旧仮名"),
                ListRow("2", "こころ", "こころ", SOSEKI)
            )
        assertEquals(listOf("2", "1"), catalog.search("こころ").works.map { it.id })
    }

    @Test
    fun needsAllTerms() {
        val catalog =
            catalogOf(
                ListRow("1", "こころ", "こころ", SOSEKI),
                ListRow("2", "こころ", "こころ", RYUNOSUKE),
                ListRow("3", "坊っちゃん", "ぼっちゃん", SOSEKI)
            )
        assertEquals(listOf("1"), catalog.search("漱石　こころ").works.map { it.id })
        assertEquals(emptyList<String>(), catalog.titles("漱石 蜘蛛"))
    }

    @Test
    fun findsWorksByTranslators() {
        val catalog =
            catalogOf(
                ListRow("1", "怪談", "かいだん", hearn),
                ListRow("1", "怪談", "かいだん", translator, role = TRANSLATOR)
            )
        assertEquals(listOf("怪談"), catalog.titles("草平 怪談"))
    }

    @Test
    fun leavesTheWorksOfAPersonToThePerson() {
        val catalog =
            catalogOf(
                ListRow("1", "羅生門", "らしょうもん", RYUNOSUKE),
                ListRow("2", "芥川の印象", "あくたがわのいんしょう", SOSEKI)
            )
        val result = catalog.search("芥川")
        assertEquals(listOf("芥川竜之介"), result.people.map { it.name })
        assertEquals(listOf("芥川の印象"), result.works.map { it.title })
    }

    @Test
    fun findsPeopleByTheStartsOfTheirNames() {
        val natsume = ListPerson("2", "夏目", "成美", "なつめ", "せいび")
        val catalog =
            catalogOf(
                ListRow("1", "こころ", "こころ", SOSEKI),
                ListRow("2", "坊っちゃん", "ぼっちゃん", SOSEKI),
                ListRow("3", "句集", "くしゅう", natsume)
            )
        assertEquals(listOf("夏目漱石", "夏目成美"), catalog.names("夏目"))
        assertEquals(listOf("夏目漱石"), catalog.names("漱"))
        assertEquals(listOf("夏目漱石"), catalog.names("ソウセキ"))
        assertEquals(listOf("夏目漱石"), catalog.names("なつめそうせき"))
    }

    @Test
    fun findsPeopleByTheStartsOfOtherPartsOfTheirNames() {
        val doyle = ListPerson("2", "ドイル", "アーサー・コナン", "ドイル", "アーサー・コナン")
        val conan = ListPerson("3", "辺見", "コナン", "へんみ", "コナン")
        val catalog =
            catalogOf(
                ListRow("1", "赤毛連盟", "あかげれんめい", doyle),
                ListRow("2", "空家の冒険", "あきやのぼうけん", doyle),
                ListRow("3", "随筆", "ずいひつ", conan)
            )
        assertEquals(listOf("ドイル アーサー・コナン"), catalog.names("コナン・ドイル"))
        assertEquals(listOf("赤毛連盟", "空家の冒険"), catalog.titles("コナン・ドイル"))
        assertEquals(listOf("ドイル アーサー・コナン"), catalog.names("ドイル コナン"))
        assertEquals(listOf("辺見コナン"), catalog.names("コナン"))
        assertEquals(emptyList<String>(), catalog.names("コナン 赤毛"))
        assertEquals(emptyList<String>(), catalog.names("ナン・ドイル"))
    }

    @Test
    fun findsNobodyByTheMiddleOfAPartOfAName() {
        val people =
            listOf(
                ListPerson("1", "金子", "ふみ子", "かねこ", "ふみこ"),
                ListPerson("2", "大東京", "太郎", "だいとうきょう", "たろう"),
                ListPerson("3", "赤星", "水竹居", "あかほし", "すいちくきょ"),
                SOSEKI
            )
        val catalog = catalogOf(*people.map { ListRow(it.id, "題", "だい", it) }.toTypedArray())
        for (query in listOf("猫", "ねこ", "東京", "とうきょう", "星", "ほし", "目")) {
            assertEquals(query, emptyList<String>(), catalog.names(query))
        }
    }

    @Test
    fun forgivesSmallTsuAndLongVowelsOnlyWithoutAResult() {
        val catalog =
            catalogOf(
                ListRow("1", "坊っちゃん", "ぼっちゃん", SOSEKI),
                ListRow("2", "ミツ", "みつ", RYUNOSUKE),
                ListRow("3", "ミー", "みー", RYUNOSUKE)
            )
        assertEquals(listOf("坊っちゃん"), catalog.titles("坊ちゃん"))
        assertEquals(listOf("ミツ"), catalog.titles("ミツ"))
    }

    @Test
    fun findsNothingWithoutLetters() {
        val catalog = catalogOf(ListRow("1", "こころ", "こころ", SOSEKI))
        assertEquals(emptyList<String>(), catalog.titles("  "))
        assertEquals(emptyList<String>(), catalog.titles("「」"))
    }

    private fun Catalog.titles(query: String) = search(query).works.map { it.title }

    private fun Catalog.names(query: String) = search(query).people.map { it.name }
}
