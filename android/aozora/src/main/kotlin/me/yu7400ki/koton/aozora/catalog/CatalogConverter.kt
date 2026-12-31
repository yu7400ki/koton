package me.yu7400ki.koton.aozora.catalog

import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.util.zip.GZIPOutputStream
import java.util.zip.ZipInputStream

/**
 * Converts the list of the works of Aozora Bunko to the form that [readCatalog] reads.
 *
 * The form is a text with tabs between the values, compressed with gzip. Its first line has the version, the [etag], the
 * [lastModified], the number of the people, and that of the works. A line for each person and for each work follows.
 *
 * @param zip the archive with the list in CSV, which has a row for each person of each work.
 * @throws IOException if the archive is damaged or lacks a necessary column.
 */
fun convertCatalog(zip: InputStream, etag: String, lastModified: String, output: OutputStream) {
    val people = LinkedHashMap<String, List<String>>()
    val works = LinkedHashMap<String, List<String>>()
    val contributions = HashMap<String, MutableList<String>>()

    ZipInputStream(zip).use { archive ->
        archive.nextEntry ?: throw IOException("The archive is empty.")
        val rows = archive.bufferedReader().csvRows().iterator()
        if (!rows.hasNext()) throw IOException("The list is empty.")
        val columns = Columns(rows.next())
        for (row in rows) {
            val value = { column: String -> columns.value(row, column) }
            val work = value("作品ID")
            val person = value("人物ID")
            people.getOrPut(person) { personFields(value) }
            works.getOrPut(work) { workFields(value) }
            contributions.getOrPut(work) { ArrayList() }.add("$person:${value("役割フラグ")}")
        }
    }

    GZIPOutputStream(output).bufferedWriter().use { writer ->
        fun writeLine(fields: List<String>) {
            writer.append(fields.joinToString("\t")).append('\n')
        }
        writeLine(listOf(CATALOG_VERSION.toString(), etag, lastModified, "${people.size}", "${works.size}"))
        people.values.sortedWith(compareBy({ it[5] }, { it[0] })).forEach(::writeLine)
        val order =
            compareBy<List<String>>(
                { it[5] },
                { leadingNumber(it[3]) ?: 0 },
                { it[4] },
                { it[9] != "新字新仮名" },
                { it[0] }
            )
        for (work in works.values.sortedWith(order)) {
            val keys = listOf(searchKeys(work[1], work[2]), searchKeys(work[3], work[4]))
            writeLine(work + contributions.getValue(work[0]).joinToString(",") + keys)
        }
    }
}

private fun personFields(value: (String) -> String): List<String> {
    val family = value("姓")
    val given = value("名")
    val familyReading = value("姓読み")
    val givenReading = value("名読み")
    return listOf(
        value("人物ID"),
        family,
        given,
        familyReading,
        givenReading,
        // The space keeps the people with the same family name together.
        "${sortKey(value("姓読みソート用"))} ${sortKey(value("名読みソート用"))}".trim(),
        value("生年月日"),
        value("没年月日"),
        searchKeys(family + given, given + family, familyReading + givenReading, givenReading + familyReading)
    )
}

private fun workFields(value: (String) -> String): List<String> {
    val textUrl = value("テキストファイルURL").takeIf { it.startsWith(SERVER) && it.endsWith(".zip") }
    return listOf(
        value("作品ID"),
        value("作品名"),
        value("作品名読み"),
        value("副題"),
        value("副題読み"),
        sortKey(value("ソート用読み").ifEmpty { value("作品名読み") }),
        value("原題"),
        value("初出").replace("<BR>", "<br>"),
        value("分類番号"),
        value("文字遣い種別"),
        value("作品著作権フラグ"),
        value("公開日"),
        value("図書カードURL"),
        textUrl.orEmpty(),
        if (textUrl == null) "" else value("テキストファイル最終更新日"),
        value("底本名1"),
        value("底本出版社名1"),
        value("底本名2"),
        value("底本出版社名2"),
        value("入力者"),
        value("校正者")
    )
}

private const val SERVER = "https://www.aozora.gr.jp/"

private fun searchKeys(vararg texts: String) = texts.joinToString("|", transform = ::searchKey)

/** The places of the columns in the rows, which are found by the [names] because columns can be added. */
private class Columns(names: List<String>) {
    private val size = names.size
    private val indices = names.withIndex().associate { (index, name) -> name.removePrefix("\uFEFF") to index }

    fun value(row: List<String>, column: String): String {
        val index = indices[column] ?: throw IOException("The list has no column $column.")
        if (row.size != size) throw IOException("A row has ${row.size} fields instead of $size.")
        return row[index].replace('\t', ' ').replace('\r', ' ').replace('\n', ' ').trim()
    }
}
