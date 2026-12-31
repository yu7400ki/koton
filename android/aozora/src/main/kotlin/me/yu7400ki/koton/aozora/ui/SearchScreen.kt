package me.yu7400ki.koton.aozora.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.aozora.R
import me.yu7400ki.koton.aozora.catalog.Catalog
import me.yu7400ki.koton.aozora.catalog.Genre
import me.yu7400ki.koton.aozora.catalog.SearchResult
import me.yu7400ki.koton.aozora.catalog.filter
import me.yu7400ki.koton.aozora.catalog.search
import me.yu7400ki.koton.aozora.library.Settings

const val SEARCH_HINT = "作品名・作家名"

/** Shows the results for the text in the field after each change of it. */
@Composable
fun SearchScreen(
    catalog: Catalog?,
    settings: Settings,
    actions: LibraryActions,
    onOpen: (Screen) -> Unit,
    onBack: () -> Unit
) {
    val field = rememberTextFieldState()
    val query = field.text.toString()
    val result = rememberComputed(catalog, query) { catalog?.search(query) }
    Column(
        Modifier.windowInsetsPadding(
            WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Top)
        )
    ) {
        SearchField(field, SEARCH_HINT, onBack) { if (query.isNotBlank()) settings.addSearch(query) }
        when {
            query.isBlank() -> RecentSearches(settings.searches) { field.setTextAndPlaceCursorAtEnd(it) }

            catalog == null || result == null -> LoadingRows()

            else ->
                SearchResults(result, catalog, settings, actions) {
                    settings.addSearch(query)
                    onOpen(it)
                }
        }
    }
}

/** A field for the words to search, with the button that closes the screen. [name] says what is searched. */
@Composable
fun SearchField(field: TextFieldState, name: String, onBack: () -> Unit, onSearch: () -> Unit = {}) {
    val focus = LocalFocusManager.current
    val requester = remember { FocusRequester() }
    var isNew by rememberSaveable { mutableStateOf(true) }
    LaunchedEffect(Unit) {
        // The keyboard would cover the results after a return from one of them.
        if (isNew) requester.requestFocus()
        isNew = false
    }
    Surface(
        Modifier.padding(16.dp, 12.dp),
        shape = CircleShape,
        color = MaterialTheme.colorScheme.surfaceContainerHigh
    ) {
        Row(Modifier.heightIn(min = 56.dp).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClick = onBack) { Icon(painterResource(R.drawable.icon_back), contentDescription = "戻る") }
            BasicTextField(
                state = field,
                modifier = Modifier.weight(1f).focusRequester(requester).semantics { contentDescription = name },
                textStyle = MaterialTheme.typography.bodyLarge.copy(color = MaterialTheme.colorScheme.onSurface),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                onKeyboardAction = {
                    onSearch()
                    focus.clearFocus()
                },
                lineLimits = TextFieldLineLimits.SingleLine,
                cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                decorator = { text ->
                    Box(Modifier.heightIn(min = 48.dp), contentAlignment = Alignment.CenterStart) {
                        if (field.text.isEmpty()) {
                            Text(name, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                        text()
                    }
                }
            )
            if (field.text.isNotEmpty()) {
                IconButton(onClick = field::clearText) {
                    Icon(painterResource(R.drawable.icon_close), contentDescription = "検索語を消去")
                }
            }
        }
    }
}

@Composable
private fun RecentSearches(searches: List<String>, onSelect: (String) -> Unit) {
    LazyColumn(contentPadding = listPadding()) {
        if (searches.isNotEmpty()) item { Heading("検索履歴", Modifier.padding(16.dp, 8.dp)) }
        items(searches) { search ->
            ListRow(search, onClick = { onSelect(search) }, trailing = { RowIcon(R.drawable.icon_history) })
        }
    }
}

@Composable
private fun SearchResults(
    result: SearchResult,
    catalog: Catalog,
    settings: Settings,
    actions: LibraryActions,
    onOpen: (Screen) -> Unit
) {
    var genre by rememberSaveable { mutableStateOf<Genre?>(null) }
    var showsAllPeople by rememberSaveable(result) { mutableStateOf(false) }
    var savedOnly by rememberSaveable { mutableStateOf(false) }
    val saved = if (savedOnly) actions.saved else null
    val list =
        remember(result, settings.modernOnly, saved, genre) {
            val works = result.works.filter { saved == null || it.id in saved }
            catalog.filter(works, settings.modernOnly, genre, result.standsAlone)
        }
    // Other results start at the top, wherever the previous ones were.
    val state = rememberSaveable(list, saver = LazyListState.Saver) { LazyListState() }
    val people = if (showsAllPeople) result.people else result.people.take(3)

    WorkFilters(settings, savedOnly, { savedOnly = it }, genre, { genre = it }, Modifier.padding(horizontal = 16.dp))
    WorkList(list, catalog, actions, onOpen, state) {
        items(people, key = { "person/${it.id}" }) { PersonRow(it, catalog, onOpen) }
        if (people.size < result.people.size) {
            item {
                TextButton({ showsAllPeople = true }, Modifier.padding(horizontal = 4.dp)) { Text("すべての作家を表示") }
            }
        }
        if (people.isNotEmpty() && result.works.isNotEmpty()) {
            item { HorizontalDivider(Modifier.padding(16.dp, 8.dp)) }
        }
        if (people.isEmpty() && result.works.isEmpty()) {
            item { Text("一致する作品や作家がありません", Modifier.padding(16.dp)) }
        }
    }
}
