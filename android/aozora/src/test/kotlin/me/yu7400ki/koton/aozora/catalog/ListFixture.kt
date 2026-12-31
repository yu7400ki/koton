package me.yu7400ki.koton.aozora.catalog

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/** A row of the list of Aozora Bunko, which says what one person did for one work. */
class ListRow(
    val id: String,
    val title: String,
    val titleReading: String,
    val person: ListPerson,
    val role: String = AUTHOR,
    val subtitle: String = "",
    val subtitleReading: String = subtitle,
    val classification: String = "NDC 913",
    val orthography: String = "新字新仮名",
    val published: String = "2020-01-02",
    val firstAppearance: String = "",
    val textUrl: String = "https://www.aozora.gr.jp/cards/${person.id}/files/${id}_ruby_1.zip",
    val isCopyrighted: Boolean = false
) {
    val values =
        mapOf(
            "作品ID" to id,
            "作品名" to title,
            "作品名読み" to titleReading,
            "ソート用読み" to titleReading,
            "副題" to subtitle,
            "副題読み" to subtitleReading,
            "原題" to "",
            "初出" to firstAppearance,
            "分類番号" to classification,
            "文字遣い種別" to orthography,
            "作品著作権フラグ" to if (isCopyrighted) "あり" else "なし",
            "公開日" to published,
            "図書カードURL" to "https://www.aozora.gr.jp/cards/${person.id}/card$id.html",
            "人物ID" to person.id,
            "姓" to person.family,
            "名" to person.given,
            "姓読み" to person.familyReading,
            "名読み" to person.givenReading,
            "姓読みソート用" to person.familyReading,
            "名読みソート用" to person.givenReading,
            "役割フラグ" to role,
            "生年月日" to person.birth,
            "没年月日" to person.death,
            "底本名1" to "底本$id",
            "底本出版社名1" to "出版社",
            "底本名2" to "",
            "底本出版社名2" to "",
            "入力者" to "入力者",
            "校正者" to "校正者",
            "テキストファイルURL" to textUrl,
            "テキストファイル最終更新日" to "2020-01-01"
        )
}

class ListPerson(
    val id: String,
    val family: String,
    val given: String,
    val familyReading: String,
    val givenReading: String,
    val birth: String = "",
    val death: String = ""
)

val SOSEKI = ListPerson("000148", "夏目", "漱石", "なつめ", "そうせき", "1867-02-09", "1916-12-09")
val RYUNOSUKE = ListPerson("000879", "芥川", "竜之介", "あくたがわ", "りゅうのすけ", "1892-03-01", "1927-07-24")

/** Returns the archive that Aozora Bunko would publish for [rows], without [missing] and with a column [added]. */
fun listZip(rows: List<ListRow>, missing: String? = null, added: String? = null): ByteArray {
    val columns = rows.first().values.keys - setOfNotNull(missing)
    val lines =
        listOf(listOfNotNull(added) + columns) +
            rows.map { row -> listOfNotNull(added?.let { "追加" }) + columns.map(row.values::getValue) }
    val csv = lines.joinToString("") { line -> line.joinToString(",") { "\"${it.replace("\"", "\"\"")}\"" } + "\r\n" }
    val bytes = ByteArrayOutputStream()
    ZipOutputStream(bytes).use { zip ->
        zip.putNextEntry(ZipEntry("list.csv"))
        zip.write("\uFEFF$csv".toByteArray())
    }
    return bytes.toByteArray()
}

fun convertedList(zip: ByteArray, etag: String = "\"tag\"", lastModified: String = "Fri, 21 Aug 2026 17:59:41 GMT") =
    ByteArrayOutputStream()
        .also { convertCatalog(ByteArrayInputStream(zip), etag, lastModified, it) }
        .toByteArray()

fun catalogOf(vararg rows: ListRow): Catalog = readCatalog(ByteArrayInputStream(convertedList(listZip(rows.toList()))))
