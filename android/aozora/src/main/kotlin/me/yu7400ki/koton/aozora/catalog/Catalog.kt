package me.yu7400ki.koton.aozora.catalog

import java.io.IOException
import java.io.InputStream
import java.util.zip.GZIPInputStream

/** The version of the form of the catalog, which rises with a change to [convertCatalog]. */
const val CATALOG_VERSION = 1

/**
 * The name of the asset with the catalog that comes with the app.
 *
 * It does not end in `.gz`, because the Android Gradle plugin unpacks the assets with such names.
 */
const val BUNDLED_CATALOG = "catalog.tsv.gzip"

/** A person who wrote, translated, or edited works. */
class Person(
    val id: String,
    val familyName: String,
    val givenName: String,
    val familyReading: String,
    val givenReading: String,
    val sortReading: String,
    val birth: String,
    val death: String,
    /** The names and the readings, each with the family name first and with the given name first. */
    val searchKeys: List<String>
) {
    /** The name as Japanese readers write it. Names from other languages have a space between their parts. */
    val name = if (familyReading.any { it in 'ァ'..'ヶ' }) "$familyName $givenName".trim() else familyName + givenName
    val reading = "$familyReading $givenReading".trim()

    /** The years of the birth and the death, or an empty text if neither is known. */
    val years: String
        get() = if (birth.isEmpty() && death.isEmpty()) "" else "${year(birth)}–${year(death)}"

    /** The search keys of the names and the readings from the start of each of their parts, as in コナン・ドイル. */
    val partKeys: List<String> by lazy {
        listOf(
            "$familyName $givenName",
            "$givenName $familyName",
            "$familyReading $givenReading",
            "$givenReading $familyReading"
        ).flatMap { name -> NAME_PART.findAll(name).map { searchKey(name.substring(it.range.first)) } }.distinct()
    }

    private fun year(date: String) = date.substringBefore('-')
}

private val NAME_PART = Regex("[\\p{L}\\p{N}]+")

/** What a [person] did for a work. */
class Contribution(val person: Person, val role: String)

const val AUTHOR = "著者"
const val TRANSLATOR = "翻訳者"

/** A book that the text of a work was taken from. */
class SourceBook(val title: String, val publisher: String)

class Work(
    val id: String,
    val title: String,
    val titleReading: String,
    val subtitle: String,
    val subtitleReading: String,
    val sortReading: String,
    val originalTitle: String,
    /** Where the work appeared first, in one line for each place. */
    val firstAppearance: String,
    val genres: Set<Genre>,
    /** Whether the characters and the kana are the old or the new ones, such as 新字新仮名. */
    val orthography: String,
    val isCopyrighted: Boolean,
    /** The day on which Aozora Bunko published the work, such as `2020-04-03`. */
    val published: String,
    val cardUrl: String,
    /** The address of the text on the server of Aozora Bunko, or null for a work that another site publishes. */
    val textUrl: String?,
    /** The day of the last change to the text, or an empty text without a [textUrl]. */
    val textUpdated: String,
    val sources: List<SourceBook>,
    val typist: String,
    val proofreader: String,
    val contributions: List<Contribution>,
    /** The search keys of the title and of its reading, with `|` between them. */
    val titleKey: String,
    /** The search keys of the subtitle and of its reading, with `|` between them. */
    val subtitleKey: String
) {
    val isModern get() = orthography == "新字新仮名"

    /** The number of the work in its series, or null if the subtitle does not start with a number. */
    val number = leadingNumber(subtitle)

    val authors: List<Person> get() = contributions.filter { it.role == AUTHOR }.map { it.person }
}

/** Returns the number at the start of the [subtitle], such as 1 for `001 金色の処女`. */
internal fun leadingNumber(subtitle: String): Int? =
    subtitle.takeWhile { it.isDigit() }.map { it.digitToInt() }.reduceOrNull { number, digit -> number * 10 + digit }

/** All works of Aozora Bunko and their people, both in the order of their readings. */
class Catalog(
    /** The `ETag` of the list that the catalog was made from. */
    val etag: String,
    /** The `Last-Modified` of the list that the catalog was made from. */
    val lastModified: String,
    val people: List<Person>,
    val works: List<Work>
) {
    private val peopleById = people.associateBy { it.id }
    private val worksById = works.associateBy { it.id }
    private val worksByPerson: Map<Person, List<Work>> =
        HashMap<Person, MutableList<Work>>().also { map ->
            for (work in works) {
                for (person in work.contributions.mapTo(LinkedHashSet()) { it.person }) {
                    map.getOrPut(person) { ArrayList() }.add(work)
                }
            }
        }
    private val seriesByTitle: Map<String, Series> =
        works
            .filter { it.number != null }
            .groupBy { it.title }
            .filterValues { it.size > 1 }
            .mapValues { (title, works) -> Series(title, works) }

    fun person(id: String): Person? = peopleById[id]

    fun work(id: String): Work? = worksById[id]

    fun series(title: String): Series? = seriesByTitle[title]

    fun series(work: Work): Series? = if (work.number == null) null else series(work.title)

    /**
     * Returns the work with the next number in the series of [work], or null when there is none. The works without a text
     * for the app do not count, and the edition in the same characters and kana comes first.
     */
    fun nextOf(work: Work): Work? {
        val later = series(work)?.works.orEmpty().filter { it.number!! > work.number!! && it.textUrl != null }
        val editions = later.filter { it.number == later.first().number }
        return editions.find { it.orthography == work.orthography } ?: editions.firstOrNull()
    }

    fun worksOf(person: Person): List<Work> = worksByPerson[person].orEmpty()

    /**
     * Returns the people of [work] with their roles, the authors first.
     *
     * Two people in one role with the same days of birth and death are two names of one person. Only the one with more
     * works is in the result.
     */
    fun creditsOf(work: Work): List<Contribution> {
        val credits = work.contributions
        return credits
            .filter { credit ->
                val names = credits.filter { it.role == credit.role && it.person.isSamePerson(credit.person) }
                credit.person == names.maxBy { worksOf(it.person).size }.person
            }.sortedBy { it.role != AUTHOR }
    }

    private fun Person.isSamePerson(other: Person) =
        this == other || (birth.isNotEmpty() && death.isNotEmpty() && birth == other.birth && death == other.death)

    /**
     * Returns the other works with the title of [work] by one of its authors, which are mostly other editions.
     *
     * The titles are compared by their readings, because editions write them differently. The works of a series are
     * compared by their numbers.
     */
    fun sameTitle(work: Work): List<Work> = work.authors.flatMapTo(LinkedHashSet()) { worksOf(it) }.filter { other ->
        other != work &&
            other.authors.any { it in work.authors } &&
            if (series(work) != null) {
                other.title == work.title && other.number == work.number
            } else {
                other.titleReading == work.titleReading && other.subtitleReading == work.subtitleReading
            }
    }
}

/**
 * Reads a catalog that [convertCatalog] wrote.
 *
 * @throws IOException if the data is damaged or has another version.
 */
fun readCatalog(input: InputStream): Catalog = GZIPInputStream(input).bufferedReader().use { reader ->
    try {
        val (version, etag, lastModified, personCount, workCount) = reader.readLine().split('\t')
        if (version.toInt() != CATALOG_VERSION) throw IOException("The catalog has the version $version.")
        val people = List(personCount.toInt()) { readPerson(reader.readLine().split('\t')) }
        val peopleById = people.associateBy { it.id }
        val works =
            List(workCount.toInt()) { readWork(reader.readLine().split('\t'), peopleById) }.sortedWith(READING_ORDER)
        Catalog(etag, lastModified, people, works)
    } catch (error: RuntimeException) {
        throw IOException("The catalog is damaged.", error)
    }
}

/** The order of the readings, in which the editions of a work in modern characters and kana are first. */
private val READING_ORDER =
    compareBy<Work>({ it.sortReading }, { it.number ?: 0 }, { it.subtitleReading }, { !it.isModern }, { it.id })

private fun readPerson(fields: List<String>) = Person(
    id = fields[0],
    familyName = fields[1],
    givenName = fields[2],
    familyReading = fields[3],
    givenReading = fields[4],
    sortReading = fields[5],
    birth = fields[6],
    death = fields[7],
    searchKeys = fields[8].split('|')
)

private fun readWork(fields: List<String>, people: Map<String, Person>) = Work(
    id = fields[0],
    title = fields[1],
    titleReading = fields[2],
    subtitle = fields[3],
    subtitleReading = fields[4],
    sortReading = fields[5],
    originalTitle = fields[6],
    firstAppearance = fields[7].replace("<br>", "\n"),
    genres = Genre.of(fields[8]),
    orthography = fields[9],
    isCopyrighted = fields[10] == "あり",
    published = fields[11],
    cardUrl = fields[12],
    textUrl = fields[13].ifEmpty { null },
    textUpdated = fields[14],
    sources =
        listOf(SourceBook(fields[15], fields[16]), SourceBook(fields[17], fields[18]))
            .filter { it.title.isNotEmpty() },
    typist = fields[19],
    proofreader = fields[20],
    contributions =
        fields[21].split(',').map {
            val (id, role) = it.split(':')
            Contribution(people.getValue(id), role)
        },
    titleKey = fields[22],
    subtitleKey = fields[23]
)
