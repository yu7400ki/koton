package me.yu7400ki.koton.aozora.catalog

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.util.zip.GZIPInputStream
import java.util.zip.GZIPOutputStream
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class CatalogConverterTest {
    private val rows =
        listOf(
            ListRow("000773", "こころ", "こころ", SOSEKI, firstAppearance = "「朝日新聞」<br>1914（大正3）年"),
            ListRow("000043", "蜘蛛の糸", "くものいと", RYUNOSUKE, textUrl = "https://example.com/43.zip")
        )

    @Test
    fun keepsTheValuesOfTheList() {
        val catalog = readCatalog(ByteArrayInputStream(convertedList(listZip(rows))))

        assertEquals("\"tag\"", catalog.etag)
        assertEquals("Fri, 21 Aug 2026 17:59:41 GMT", catalog.lastModified)
        assertEquals(listOf("芥川竜之介", "夏目漱石"), catalog.people.map { it.name })
        assertEquals("1867–1916", catalog.person("000148")?.years)
        val work = catalog.work("000773")!!
        assertEquals("「朝日新聞」\n1914（大正3）年", work.firstAppearance)
        assertEquals(setOf(Genre.Fiction), work.genres)
        assertEquals("https://www.aozora.gr.jp/cards/000148/files/000773_ruby_1.zip", work.textUrl)
        assertEquals(listOf("底本000773"), work.sources.map { it.title })
    }

    @Test
    fun hasNoTextOfOtherServers() {
        assertNull(readCatalog(ByteArrayInputStream(convertedList(listZip(rows)))).work("000043")!!.textUrl)
    }

    @Test
    fun joinsTheRowsOfAWork() {
        val catalog =
            catalogOf(
                ListRow("1", "作品", "さくひん", SOSEKI),
                ListRow("2", "別の作品", "べつのさくひん", SOSEKI),
                ListRow("1", "作品", "さくひん", RYUNOSUKE, role = TRANSLATOR)
            )
        val work = catalog.work("1")!!
        assertEquals(
            listOf("夏目漱石" to AUTHOR, "芥川竜之介" to TRANSLATOR),
            work.contributions.map {
                it.person.name to it.role
            }
        )
        assertEquals(2, catalog.works.size)
    }

    @Test
    fun readsQuotationMarksWithinAField() {
        val title = "\"引用\", と\"\"改行"
        assertEquals(title, catalogOf(ListRow("1", title, "いんよう", SOSEKI)).works.single().title)
    }

    @Test
    fun acceptsNewColumns() {
        val catalog = readCatalog(ByteArrayInputStream(convertedList(listZip(rows, added = "新しい列"))))
        assertEquals(listOf("蜘蛛の糸", "こころ"), catalog.works.map { it.title })
    }

    @Test
    fun rejectsAListWithoutANecessaryColumn() {
        assertThrows(IOException::class.java) { convertedList(listZip(rows, missing = "底本名1")) }
    }

    @Test
    fun rejectsDamagedArchives() {
        val zip = listZip(rows)
        assertThrows(IOException::class.java) { convertedList(zip.copyOf(zip.size / 2)) }
        assertThrows(IOException::class.java) { convertedList("<html></html>".toByteArray()) }
    }

    @Test
    fun rejectsDamagedCatalogsAndOtherVersions() {
        val catalog = convertedList(listZip(rows))
        assertThrows(IOException::class.java) { readCatalog(ByteArrayInputStream(catalog.copyOf(catalog.size / 2))) }

        val text = GZIPInputStream(ByteArrayInputStream(catalog)).readBytes().decodeToString()
        assertThrows(IOException::class.java) { readCatalog(gzip(text.replaceFirst("$CATALOG_VERSION", "0"))) }
        assertThrows(IOException::class.java) { readCatalog(gzip(text.substringBeforeLast("蜘蛛"))) }
    }

    @Test
    fun appComesWithACatalog() {
        val catalog = File("src/main/assets/$BUNDLED_CATALOG").inputStream().use(::readCatalog)
        assertTrue(catalog.works.size >= 17_000)
        assertTrue(catalog.people.size >= 1_300)
    }

    private fun gzip(text: String) = ByteArrayInputStream(
        ByteArrayOutputStream().also { bytes ->
            GZIPOutputStream(bytes).use { it.write(text.toByteArray()) }
        }.toByteArray()
    )
}
