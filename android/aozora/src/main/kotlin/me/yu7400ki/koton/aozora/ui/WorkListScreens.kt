package me.yu7400ki.koton.aozora.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.ToggleButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.aozora.catalog.AUTHOR
import me.yu7400ki.koton.aozora.catalog.Catalog
import me.yu7400ki.koton.aozora.catalog.Genre
import me.yu7400ki.koton.aozora.catalog.Person
import me.yu7400ki.koton.aozora.catalog.TRANSLATOR
import me.yu7400ki.koton.aozora.catalog.Work
import me.yu7400ki.koton.aozora.catalog.filter
import me.yu7400ki.koton.aozora.library.Settings

/** The works of the person with [id]. */
@Composable
fun PersonScreen(
    catalog: Catalog?,
    id: String,
    settings: Settings,
    actions: LibraryActions,
    onOpen: (Screen) -> Unit,
    onBack: () -> Unit
) {
    val person = catalog?.person(id)
    var genre by rememberSaveable { mutableStateOf<Genre?>(null) }
    var role by rememberSaveable { mutableStateOf(AUTHOR) }
    val roles = remember(person) { person?.let(catalog::worksOf).orEmpty().groupBy { it.roleOf(person) } }
    WorkListScreen(
        title = person?.name.orEmpty(),
        catalog = catalog,
        settings = settings,
        actions = actions,
        works = roles[role] ?: roles.values.firstOrNull().orEmpty(),
        genre = genre,
        onGenre = { genre = it },
        style = RowStyle(person = person),
        isInReadingOrder = true,
        onOpen = onOpen,
        onBack = onBack
    ) {
        if (person != null) Detail(person.reading, person.years)
        if (roles.size > 1) RoleButtons(role) { role = it }
    }
}

/** Returns [TRANSLATOR] if [person] only translated this work, and [AUTHOR] for all other roles. */
private fun Work.roleOf(person: Person?) =
    if (contributions.filter { it.person == person }.all { it.role == TRANSLATOR }) TRANSLATOR else AUTHOR

@Composable
private fun RoleButtons(selected: String, onSelect: (String) -> Unit) {
    Row(
        Modifier.padding(top = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween)
    ) {
        for (role in listOf(AUTHOR, TRANSLATOR)) {
            ToggleButton(
                checked = role == selected,
                onCheckedChange = { onSelect(role) },
                modifier = Modifier.semantics { this.role = Role.RadioButton },
                shapes =
                    if (role == AUTHOR) {
                        ButtonGroupDefaults.connectedLeadingButtonShapes()
                    } else {
                        ButtonGroupDefaults.connectedTrailingButtonShapes()
                    }
            ) { Text(role) }
        }
    }
}

@Composable
fun GenreScreen(
    catalog: Catalog?,
    genre: Genre,
    settings: Settings,
    actions: LibraryActions,
    onOpen: (Screen) -> Unit,
    onBack: () -> Unit
) {
    WorkListScreen(
        title = genre.label,
        catalog = catalog,
        settings = settings,
        actions = actions,
        works = catalog?.works.orEmpty(),
        genre = genre,
        isInReadingOrder = true,
        onOpen = onOpen,
        onBack = onBack
    )
}

@Composable
fun NewWorksScreen(
    catalog: Catalog?,
    settings: Settings,
    actions: LibraryActions,
    onOpen: (Screen) -> Unit,
    onBack: () -> Unit
) {
    WorkListScreen(
        title = "新着",
        catalog = catalog,
        settings = settings,
        actions = actions,
        works = remember(catalog) { catalog?.works.orEmpty().sortedByDescending { it.published } },
        style = RowStyle(showsDate = true),
        standsAlone = { true },
        onOpen = onOpen,
        onBack = onBack
    )
}

/** The works of the series with the [title], in the order of their numbers. */
@Composable
fun SeriesScreen(
    catalog: Catalog?,
    title: String,
    settings: Settings,
    actions: LibraryActions,
    onOpen: (Screen) -> Unit,
    onBack: () -> Unit
) {
    val series = catalog?.series(title)
    WorkListScreen(
        title = title,
        catalog = catalog,
        settings = settings,
        actions = actions,
        works = series?.installments.orEmpty(),
        style = RowStyle(person = series?.author, inSeries = true),
        standsAlone = { true },
        onOpen = onOpen,
        onBack = onBack
    ) { series?.author?.let { Detail(it.name) } }
}

/** A list of [works] below their [title], with the filters. The menu of the genres is there only with [onGenre]. */
@Composable
private fun WorkListScreen(
    title: String,
    catalog: Catalog?,
    settings: Settings,
    actions: LibraryActions,
    works: List<Work>,
    onOpen: (Screen) -> Unit,
    onBack: () -> Unit,
    genre: Genre? = null,
    onGenre: ((Genre?) -> Unit)? = null,
    style: RowStyle = RowStyle(),
    isInReadingOrder: Boolean = false,
    standsAlone: (Work) -> Boolean = { false },
    details: @Composable () -> Unit = {}
) {
    val state = rememberLazyListState()
    val isScrolled by remember { derivedStateOf { state.firstVisibleItemIndex > 0 } }
    var savedOnly by rememberSaveable { mutableStateOf(false) }
    val saved = if (savedOnly) actions.saved else null
    val list =
        rememberComputed(catalog, works, settings.modernOnly, saved, genre) {
            catalog?.filter(works.filter { saved == null || it.id in saved }, settings.modernOnly, genre, standsAlone)
        }
    Column(Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))) {
        ScreenBar(title, isScrolled, onBack)
        val header = @Composable {
            Column(Modifier.padding(horizontal = 16.dp)) {
                ScreenTitle(title)
                details()
                WorkFilters(settings, savedOnly, { savedOnly = it }, genre, onGenre, Modifier.padding(top = 8.dp))
            }
        }
        if (catalog == null || list == null) {
            header()
            LoadingRows()
        } else {
            WorkList(
                list,
                catalog,
                actions,
                onOpen,
                state,
                style,
                hasHeadings = isInReadingOrder,
                hasIndex = isInReadingOrder && list.rows.size > 50
            ) { item { header() } }
        }
    }
}
