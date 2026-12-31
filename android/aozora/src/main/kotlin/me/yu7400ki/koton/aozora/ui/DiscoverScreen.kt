package me.yu7400ki.koton.aozora.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SuggestionChip
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.aozora.R
import me.yu7400ki.koton.aozora.catalog.Catalog
import me.yu7400ki.koton.aozora.catalog.Genre
import me.yu7400ki.koton.aozora.catalog.SingleRow
import me.yu7400ki.koton.aozora.library.Settings

private const val NEW_WORKS = 10

/** The ways to the works: a search, the people, the genres, and the works that Aozora Bunko published last. */
@Composable
fun DiscoverScreen(catalog: Catalog?, settings: Settings, actions: LibraryActions, onOpen: (Screen) -> Unit) {
    val modernOnly = settings.modernOnly
    val newWorks =
        rememberComputed(catalog, modernOnly) {
            val works = catalog?.works?.filter { !modernOnly || it.isModern }
            works?.sortedByDescending { it.published }?.take(NEW_WORKS)
        }
    LazyColumn(
        Modifier.windowInsetsPadding(
            WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Top)
        ),
        contentPadding = listPadding()
    ) {
        item { SearchButton(Modifier.padding(16.dp, 12.dp)) { onOpen(Screen(ScreenKind.Search)) } }
        item { Heading("作家", Modifier.padding(16.dp, 8.dp)) }
        item { KanaButtons(Modifier.padding(horizontal = 16.dp)) { onOpen(Screen(ScreenKind.People, "$it")) } }
        item { Heading("分類", Modifier.padding(start = 16.dp, top = 20.dp)) }
        item { GenreChips(Modifier.padding(horizontal = 16.dp)) { onOpen(Screen(ScreenKind.Genre, it.name)) } }
        item { NewWorksHeading { onOpen(Screen(ScreenKind.NewWorks)) } }
        if (catalog == null || newWorks == null) {
            item { LoadingRows(NEW_WORKS) }
        } else {
            items(newWorks, key = { it.id }) {
                WorkRowItem(SingleRow(it), catalog, actions, onOpen, RowStyle(showsDate = true))
            }
        }
    }
}

/** Looks like the field of the search screen, which it opens. */
@Composable
private fun SearchButton(modifier: Modifier, onClick: () -> Unit) {
    Surface(
        onClick,
        modifier.fillMaxWidth(),
        shape = CircleShape,
        color = MaterialTheme.colorScheme.surfaceContainerHigh
    ) {
        Row(
            Modifier.heightIn(min = 56.dp).padding(horizontal = 16.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Icon(painterResource(R.drawable.icon_search), contentDescription = null)
            Text(SEARCH_HINT, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
private fun KanaButtons(modifier: Modifier, onClick: (Char) -> Unit) {
    val wide = LocalWindowInfo.current.containerDpSize.width >= 600.dp
    Column(modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for (row in KANA_ROWS.chunked(if (wide) 10 else 5)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (kana in row) {
                    FilledTonalButton(
                        onClick = { onClick(kana) },
                        modifier = Modifier.weight(1f).heightIn(min = 48.dp),
                        shape = RoundedCornerShape(16.dp),
                        contentPadding = PaddingValues()
                    ) {
                        Text(
                            "$kana",
                            Modifier.clearAndSetSemantics { contentDescription = "${kana}行の作家" },
                            style = MaterialTheme.typography.titleMediumEmphasized
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun GenreChips(modifier: Modifier, onClick: (Genre) -> Unit) {
    FlowRow(modifier, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        for (genre in Genre.entries) SuggestionChip(onClick = { onClick(genre) }, label = { Text(genre.label) })
    }
}

@Composable
private fun NewWorksHeading(onClick: () -> Unit) {
    Row(
        Modifier
            .padding(top = 12.dp)
            .fillMaxWidth()
            .clickable(onClickLabel = "すべての新着を表示", onClick = onClick)
            .semantics { heading() }
            .heightIn(min = 48.dp)
            .padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Heading("新着", Modifier.weight(1f))
        RowIcon(R.drawable.icon_chevron)
    }
}
