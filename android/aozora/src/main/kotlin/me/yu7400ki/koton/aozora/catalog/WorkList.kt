package me.yu7400ki.koton.aozora.catalog

/** The works with one title whose subtitles start with numbers, in the order of the numbers. */
class Series(val title: String, works: List<Work>) {
    val works = works.sortedBy { it.number }

    /** One work for each number, which is the one in modern characters and kana if there is one. */
    val installments: List<Work> =
        this.works.groupBy { it.number }.values.map { editions -> editions.firstOrNull { it.isModern } ?: editions[0] }

    /** The author of the most works. Prefaces and comments can be by other authors. */
    val author: Person? = works.flatMap { it.authors }.groupingBy { it }.eachCount().maxByOrNull { it.value }?.key
}

/** A row of a list of works. */
sealed interface WorkRow {
    val id: String
    val sortReading: String

    /** The number of the works behind the row. */
    val count: Int
}

class SingleRow(val work: Work) : WorkRow {
    override val id get() = work.id
    override val sortReading get() = work.sortReading
    override val count get() = 1
}

/** A row for the [works] of a [series] in the list, which leads to all works of the series. */
class SeriesRow(val series: Series, val works: List<Work>) : WorkRow {
    override val id get() = series.title
    override val sortReading get() = works.first().sortReading
    override val count = works.distinctBy { it.number }.size
}

/** A list of works after a filter. */
class FilteredWorks(
    val rows: List<WorkRow>,
    /** The rows that the filter hides only because of the characters and the kana. */
    val otherOrthography: List<WorkRow>,
    /** The rows that the filter hides because the works have no genre yet. */
    val withoutGenre: List<WorkRow>
)

val List<WorkRow>.workCount get() = sumOf { it.count }

/**
 * Returns the works that are in modern characters and kana, if [modernOnly] is true, and of the [genre], if it is given.
 *
 * The works of a series have one row, except for those that [standsAlone] selects.
 */
fun Catalog.filter(
    works: List<Work>,
    modernOnly: Boolean,
    genre: Genre? = null,
    standsAlone: (Work) -> Boolean = { false }
): FilteredWorks {
    fun seriesOf(work: Work) = if (standsAlone(work)) null else series(work)

    fun rows(works: List<Work>): List<WorkRow> {
        val groups = works.groupBy(::seriesOf)
        return works.mapNotNull { work ->
            val series = seriesOf(work)
            val members = groups.getValue(series)
            when {
                series == null || members.all { it.number == work.number } -> SingleRow(work)
                work == members.first() -> SeriesRow(series, members)
                else -> null
            }
        }
    }

    val (modern, old) = works.partition { !modernOnly || it.isModern }
    val rows = rows(modern.filter { genre == null || genre in it.genres })
    val series = rows.filterIsInstance<SeriesRow>().map { it.series }

    // The other works of a series are found from its row.
    fun hiddenRows(works: List<Work>) = rows(works.filter { seriesOf(it) !in series })
    return FilteredWorks(
        rows = rows,
        otherOrthography = hiddenRows(old.filter { genre == null || genre in it.genres }),
        withoutGenre =
            if (genre == null || genre == Genre.None) {
                emptyList()
            } else {
                hiddenRows(modern.filter { Genre.None in it.genres })
            }
    )
}
