package me.yu7400ki.koton.aozora.catalog

/**
 * A class of works after the Nippon Decimal Classification.
 *
 * In the numbers of literature, which start with 9, the second digit is the language and the third is the form. Those
 * that start with 90 are about literature as a whole, and their third digit is not a form.
 */
enum class Genre(val label: String, private val matches: (number: String) -> Boolean) {
    Fiction("小説・物語", { it.isLiterature('3') }),
    Essays("随筆・評論", { it.startsWith("90") || (it.startsWith("9") && it.last() !in "12356") }),
    Poetry("詩歌", { it.isLiterature('1') }),
    Children("児童書", { false }),
    Foreign("外国の文学", { it.startsWith("9") && it[1] in '2'..'9' }),
    Drama("戯曲", { it.isLiterature('2') }),
    Diaries("日記・紀行・記録", { it.isLiterature('5') || it.isLiterature('6') }),
    History("歴史・伝記・地理", { it.startsWith("2") }),
    Thought("思想・宗教", { it.startsWith("1") }),
    Society("社会・民俗", { it.startsWith("3") }),
    Science("科学・技術", { it[0] in '4'..'6' }),
    Arts("芸術・スポーツ", { it.startsWith("7") }),
    General("総記・ことば", { it[0] == '0' || it[0] == '8' }),
    None("分類なし", { false });

    companion object {
        /** Returns the genres of the [classification] of a work, such as `NDC K913 914`. */
        fun of(classification: String): Set<Genre> {
            val numbers = NUMBER.findAll(classification).map { it.value }.toList()
            if (numbers.isEmpty()) return setOf(None)
            return entries.filterTo(LinkedHashSet()) { genre ->
                numbers.any { number ->
                    if (genre == Children) number.startsWith("K") else genre.matches(number.removePrefix("K"))
                }
            }
        }
    }
}

private val NUMBER = Regex("K?[0-9]{3}")

private fun String.isLiterature(form: Char) = startsWith("9") && this[1] != '0' && last() == form
