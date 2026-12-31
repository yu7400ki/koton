package me.yu7400ki.koton.aozora.reader

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.aozora.ui.Heading
import me.yu7400ki.koton.aozora.ui.SearchField
import me.yu7400ki.koton.aozora.ui.listPadding
import me.yu7400ki.koton.aozora.ui.rememberComputed

/** Finds the text of [field] in [document], over the whole reader. [onOpen] gets one of the places and all of them. */
@Composable
internal fun TextSearch(
    document: Document,
    field: TextFieldState,
    onOpen: (PositionRange, List<PositionRange>) -> Unit,
    onClose: () -> Unit
) {
    BackHandler(onBack = onClose)
    val query = field.text.toString()
    val found = rememberComputed(document, query) { document.search(query) }
    Surface(Modifier.fillMaxSize().semantics { paneTitle = "本文を検索" }) {
        Column(
            Modifier.windowInsetsPadding(
                WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Top)
            )
        ) {
            SearchField(field, "本文を検索", onClose)
            if (query.isBlank() || found == null) return@Column
            Heading(
                if (found.isEmpty()) "一致する箇所がありません" else "%,d 件".format(found.size),
                Modifier.padding(16.dp, 8.dp).semantics { liveRegion = LiveRegionMode.Polite }
            )
            LazyColumn(contentPadding = listPadding()) {
                items(found) { place -> FoundText(document, place) { onOpen(place, found) } }
            }
        }
    }
}

@Composable
private fun FoundText(document: Document, place: PositionRange, onClick: () -> Unit) {
    val color = MaterialTheme.colorScheme.primary
    val text =
        remember(document, place, color) {
            val context = document.contextOf(place)
            buildAnnotatedString {
                append(context.text)
                addStyle(SpanStyle(color, fontWeight = FontWeight.Bold), context.match.first, context.match.last + 1)
            }
        }
    Text(
        text,
        Modifier.fillMaxWidth().clickable(onClick = onClick).heightIn(min = 48.dp).padding(16.dp, 12.dp),
        overflow = TextOverflow.Ellipsis,
        maxLines = 2,
        style = MaterialTheme.typography.bodyLarge
    )
}
