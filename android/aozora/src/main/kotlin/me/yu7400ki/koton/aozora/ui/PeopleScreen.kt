package me.yu7400ki.koton.aozora.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import kotlinx.coroutines.launch
import me.yu7400ki.koton.aozora.R
import me.yu7400ki.koton.aozora.catalog.Catalog
import me.yu7400ki.koton.aozora.catalog.Person

/** All people, starting at those of the row of [kana]. */
@Composable
fun PeopleScreen(catalog: Catalog?, kana: String, onOpen: (Screen) -> Unit, onBack: () -> Unit) {
    Column(Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))) {
        ScreenBar("作家", showsTitle = true, onBack)
        if (catalog == null) LoadingRows() else PeopleList(catalog, kana, onOpen)
    }
}

@Composable
private fun PeopleList(catalog: Catalog, kana: String, onOpen: (Screen) -> Unit) {
    // Each heading is a kana, and the people with that kana follow.
    val items =
        remember(catalog) {
            catalog.people.groupBy { kanaHeading(it.sortReading) }.flatMap { (kana, people) -> listOf(kana) + people }
        }

    fun placeOf(kana: String) = items.indexOfFirst { it is String && it >= kana }.coerceAtLeast(0)
    val state = rememberLazyListState(placeOf(kana))
    val scope = rememberCoroutineScope()
    Box {
        LazyColumn(Modifier.fillMaxSize(), state, contentPadding = listPadding()) {
            items(items, key = { if (it is Person) it.id else it }, contentType = { it::class }) {
                when (it) {
                    is Person -> PersonRow(it, catalog, onOpen, Modifier.padding(end = KanaIndexWidth))
                    is String -> KanaHeading(it)
                }
            }
        }
        KanaIndex(
            onSelect = { scope.launch { state.scrollToItem(placeOf("$it")) } },
            modifier = Modifier.align(Alignment.CenterEnd)
        )
    }
}

@Composable
fun PersonRow(person: Person, catalog: Catalog, onOpen: (Screen) -> Unit, modifier: Modifier = Modifier) {
    ListRow(
        title = person.name,
        modifier = modifier,
        onClick = { onOpen(Screen(ScreenKind.Person, person.id)) },
        details = {
            Detail(person.reading, person.years, "${catalog.worksOf(person).size} 作品")
        },
        trailing = { RowIcon(R.drawable.icon_chevron) }
    )
}
