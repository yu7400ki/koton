package me.yu7400ki.koton.aozora.catalog

/**
 * The [people] and the [works] that a search found, each in the order in which they are shown.
 *
 * [standsAlone] tells whether a work of a series was found by its subtitle, which its series would hide.
 */
class SearchResult(val people: List<Person>, val works: List<Work>, val standsAlone: (Work) -> Boolean)

/** Returns the people and the works that have all terms of [query], which are separated by spaces. */
fun Catalog.search(query: String): SearchResult {
    val terms = query.split(' ', '\u3000').map(::searchKey).filter { it.isNotEmpty() }
    val result = search(terms) { it }
    if (result.people.isNotEmpty() || result.works.isNotEmpty()) return result
    return search(terms.map(::looseKey).filter { it.isNotEmpty() }, ::looseKey)
}

/** Searches for [terms] in the keys of the catalog after [transform]. */
private fun Catalog.search(terms: List<String>, transform: (String) -> String): SearchResult {
    if (terms.isEmpty()) return SearchResult(emptyList(), emptyList()) { false }

    val found =
        people
            .filter { person ->
                val keys = person.searchKeys.map(transform)
                terms.all { term -> keys.any { it.startsWith(term) } }
            }

    // The works of a person whose name was entered are behind the row of the person.
    val namesByTerm =
        terms.associateWith { term ->
            if (found.isNotEmpty()) {
                emptySet()
            } else {
                people.filterTo(HashSet()) { person -> person.searchKeys.any { term in transform(it) } }
            }
        }

    // A name such as コナン・ドイル is only the end of the names of a person.
    val shownPeople = found.ifEmpty { people.filter { person -> terms.all { person in namesByTerm.getValue(it) } } }

    fun Work.isFound(inSubtitle: Boolean) = terms.all { term ->
        term in transform(titleKey) ||
            (inSubtitle && term in transform(subtitleKey)) ||
            contributions.any { it.person in namesByTerm.getValue(term) }
    }

    fun rank(work: Work): Int {
        val key = transform(work.titleKey)
        return when {
            terms.any { key.startsWith("$it|") } -> 0
            terms.any { key.startsWith(it) } -> 1
            terms.any { "|$it" in key } -> 2
            else -> 3
        }
    }
    // The sort keeps the works of a rank in the order of their readings.
    val works = works.filter { it.isFound(inSubtitle = true) }.sortedBy(::rank)
    return SearchResult(shownPeople.sortedByDescending { worksOf(it).size }, works) { !it.isFound(inSubtitle = false) }
}
