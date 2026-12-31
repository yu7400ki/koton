package me.yu7400ki.koton.aozora.reader

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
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
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.paneTitle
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
import me.yu7400ki.koton.aozora.library.ReaderSettings
import me.yu7400ki.koton.aozora.ui.Heading
import me.yu7400ki.koton.aozora.ui.listPadding
import me.yu7400ki.koton.aozora.ui.percentOf

/** A sheet from the lower edge, above which some of the text stays in its own color. */
@Composable
private fun ReaderSheet(name: String, onClose: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    val window = LocalWindowInfo.current.containerDpSize.height
    ModalBottomSheet(
        onDismissRequest = onClose,
        modifier = Modifier.semantics { paneTitle = name },
        sheetState =
            rememberBottomSheetState(SheetValue.Hidden, enabledValues = setOf(SheetValue.Hidden, SheetValue.Expanded)),
        scrimColor = Color.Transparent
    ) {
        Column(Modifier.heightIn(max = maxOf(window - 240.dp, window * 0.6f)), content = content)
    }
}

/** The sheet with the choices for the look of the text. */
@Composable
internal fun DisplaySheet(settings: ReaderSettings, onChange: (ReaderSettings) -> Unit, onClose: () -> Unit) {
    ReaderSheet("表示", onClose) {
        ReaderSettingChoices(
            settings,
            onChange,
            Modifier.verticalScroll(rememberScrollState()).padding(16.dp, 0.dp, 16.dp, 16.dp)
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
    ReaderSheet("目次", onClose) {
        Heading("目次", Modifier.padding(16.dp, 0.dp, 16.dp, 8.dp))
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
 * The bookmarks of a work in the order of the text. One that is removed stays in the list, with a button that brings it
 * back, until the sheet closes.
 *
 * @param onRemove removes a bookmark and returns the function that brings it back.
 */
@Composable
fun BookmarkSheet(
    bookmarks: List<Bookmark>,
    onOpen: (Bookmark) -> Unit,
    onRemove: (Bookmark) -> () -> Unit,
    onClose: () -> Unit
) {
    val shown = remember { bookmarks }
    val removed = remember { mutableStateMapOf<Long, () -> Unit>() }
    ReaderSheet("しおり", onClose) {
        Heading("しおり", Modifier.padding(16.dp, 0.dp, 16.dp, 8.dp))
        LazyColumn(contentPadding = listPadding()) {
            items(shown, key = { it.id }) { bookmark ->
                val restore = removed[bookmark.id]
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clickable(enabled = restore == null) { onOpen(bookmark) }
                        .padding(start = 16.dp, end = 4.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Column(Modifier.weight(1f).padding(vertical = 8.dp).alpha(if (restore == null) 1f else 0.5f)) {
                        Text(
                            bookmark.excerpt,
                            overflow = TextOverflow.Ellipsis,
                            maxLines = 2,
                            style = MaterialTheme.typography.bodyLarge
                        )
                        val day = Instant.ofEpochMilli(bookmark.createdAt).atZone(ZoneId.systemDefault())
                        Text(
                            "${percentOf(bookmark.place)}・${day.format(dayFormat)}",
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            style = MaterialTheme.typography.bodySmall
                        )
                    }
                    if (restore == null) {
                        IconButton({ removed[bookmark.id] = onRemove(bookmark) }) {
                            Icon(painterResource(R.drawable.icon_close), contentDescription = "しおりを外す")
                        }
                    } else {
                        TextButton({ removed.remove(bookmark.id)?.invoke() }) { Text("元に戻す") }
                    }
                }
            }
        }
    }
}
