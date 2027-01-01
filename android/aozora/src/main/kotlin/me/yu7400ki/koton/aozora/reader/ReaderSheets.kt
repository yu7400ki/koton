package me.yu7400ki.koton.aozora.reader

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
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
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.aozora.R
import me.yu7400ki.koton.aozora.library.Bookmark
import me.yu7400ki.koton.aozora.library.Library
import me.yu7400ki.koton.aozora.library.ReaderSettings
import me.yu7400ki.koton.aozora.ui.listPadding
import me.yu7400ki.koton.aozora.ui.percentOf
import me.yu7400ki.koton.aozora.ui.spokenName

/** The sheet with the choices for the look of the text. */
@Composable
internal fun DisplaySheet(settings: ReaderSettings, onChange: (ReaderSettings) -> Unit, onClose: () -> Unit) {
    ReaderSheet("表示", hasHeading = false, hidesStatusBar = true, onClose) {
        ReaderSettingChoices(
            settings,
            onChange,
            Modifier
                .verticalScroll(rememberScrollState())
                .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom))
                .padding(16.dp, 0.dp, 16.dp, 16.dp)
        )
    }
}

/** The headings of the text, of which the one before [position] is selected. */
@Composable
internal fun ContentsSheet(
    headlines: List<Headline>,
    position: TextPosition,
    onOpen: (TextPosition) -> Unit,
    onClose: () -> Unit
) {
    val current = headlines.indexOfLast { it.position <= position }
    // The levels of a work can start below the highest one.
    val top = headlines.minOf { it.level }
    ReaderSheet("目次", hasHeading = true, hidesStatusBar = true, onClose) {
        LazyColumn(
            state = rememberLazyListState((current - 2).coerceAtLeast(0)),
            contentPadding = listPadding()
        ) {
            itemsIndexed(headlines) { index, headline ->
                val isCurrent = index == current
                Text(
                    headline.text,
                    Modifier
                        .fillMaxWidth()
                        .selectable(isCurrent) { onOpen(headline.position) }
                        .heightIn(min = 48.dp)
                        .padding(
                            start = 16.dp + 16.dp * (headline.level - top),
                            top = 12.dp,
                            end = 16.dp,
                            bottom = 12.dp
                        ),
                    color = if (isCurrent) MaterialTheme.colorScheme.primary else Color.Unspecified,
                    style =
                        MaterialTheme.typography.run { if (isCurrent) bodyLargeEmphasized else bodyLarge }
                )
            }
        }
    }
}

private val dayFormat = DateTimeFormatter.ofPattern("M月d日", Locale.JAPAN)

/**
 * The bookmarks of the work with [workId] in the order of the text. One that is removed stays in the list, with a button
 * that brings it back, until the sheet closes.
 *
 * @param hidesStatusBar whether the status bar is hidden below the sheet.
 */
@Composable
fun BookmarkSheet(
    library: Library,
    workId: String,
    hidesStatusBar: Boolean,
    onOpen: (Bookmark) -> Unit,
    onClose: () -> Unit
) {
    val shown = rememberSaveable { library.bookmarksOf(workId).map { it.id }.toLongArray() }
    ReaderSheet("しおり", hasHeading = true, hidesStatusBar, onClose) {
        LazyColumn(contentPadding = listPadding()) {
            items(shown.toList().mapNotNull(library::bookmark), key = { it.id }) { bookmark ->
                val isRemoved = !library.hasBookmark(bookmark.id)
                val day = Instant.ofEpochMilli(bookmark.createdAt).atZone(ZoneId.systemDefault())
                val detail = "${percentOf(bookmark.place)}・${day.format(dayFormat)}"
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clickable(enabled = !isRemoved) { onOpen(bookmark) }
                        .semantics { contentDescription = spokenName(bookmark.excerpt, detail) }
                        .padding(start = 16.dp, end = 4.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column(Modifier.weight(1f).padding(vertical = 8.dp).alpha(if (isRemoved) 0.5f else 1f)) {
                        Text(
                            bookmark.excerpt,
                            overflow = TextOverflow.Ellipsis,
                            maxLines = 2,
                            style = MaterialTheme.typography.bodyLarge
                        )
                        Text(
                            detail,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            style = MaterialTheme.typography.bodySmall
                        )
                    }
                    if (isRemoved) {
                        TextButton({ library.restoreBookmark(bookmark.id) }) { Text("元に戻す") }
                    } else {
                        IconButton({ library.removeBookmarks(listOf(bookmark)) }) {
                            Icon(painterResource(R.drawable.icon_close), contentDescription = "しおりを外す")
                        }
                    }
                }
            }
        }
    }
}
