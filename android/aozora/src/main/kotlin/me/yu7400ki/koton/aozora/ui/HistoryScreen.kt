package me.yu7400ki.koton.aozora.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import me.yu7400ki.koton.aozora.R
import me.yu7400ki.koton.aozora.catalog.Catalog
import me.yu7400ki.koton.aozora.library.Record

/** The opened works by the days on which they were opened last. */
@Composable
fun HistoryScreen(
    history: List<Record>,
    catalog: Catalog?,
    actions: LibraryActions,
    onOpen: (Screen) -> Unit,
    onDiscover: () -> Unit
) {
    val insets = WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Top)
    val days = remember(history) { history.groupBy { dayOf(it.openedAt ?: 0) } }
    Column(Modifier.windowInsetsPadding(insets)) {
        val title = @Composable { TabTitle("履歴", Modifier.padding(horizontal = 16.dp)) }
        if (history.isEmpty()) {
            title()
            EmptyScreen(onDiscover)
            return
        }
        LazyColumn(contentPadding = listPadding()) {
            item { title() }
            for ((day, records) in days) {
                item(key = "$day") { Heading(nameOf(day), Modifier.padding(16.dp, 16.dp, 16.dp, 4.dp)) }
                items(records, key = { it.work.id }, contentType = { Record::class }) {
                    HistoryRow(it, catalog?.work(it.work.id)?.isCopyrighted == true, actions, onOpen)
                }
            }
        }
    }
}

private fun dayOf(time: Long): LocalDate = Instant.ofEpochMilli(time).atZone(ZoneId.systemDefault()).toLocalDate()

private fun nameOf(day: LocalDate): String {
    val today = LocalDate.now()
    return when (day) {
        today -> "今日"
        today.minusDays(1) -> "昨日"
        else -> shortDate(day)
    }
}

@Composable
private fun HistoryRow(record: Record, isCopyrighted: Boolean, actions: LibraryActions, onOpen: (Screen) -> Unit) {
    val work = record.work
    ListRow(
        title = work.title,
        subtitle = work.subtitle,
        onClick = { onOpen(Screen(ScreenKind.Work, work.id)) },
        details = listOf(work.authors),
        tags = listOfNotNull(COPYRIGHTED.takeIf { isCopyrighted }),
        states = listOfNotNull(record.readingState),
        trailing = { ReadingState(record) }
    ) { WorkMenu(record, actions) }
}

@Composable
private fun WorkMenu(record: Record, actions: LibraryActions) {
    var isOpen by remember { mutableStateOf(false) }
    Box {
        IconButton(onClick = { isOpen = true }) {
            Icon(painterResource(R.drawable.icon_more), contentDescription = "${record.work.title}の操作")
        }
        DropdownMenu(isOpen, onDismissRequest = { isOpen = false }) {
            DropdownMenuItem(
                text = { Text(if (record.shelvedAt == null) "本棚に追加" else "本棚から削除") },
                onClick = {
                    isOpen = false
                    actions.toggleShelf(record.work)
                }
            )
            DropdownMenuItem(
                text = { Text("履歴から削除") },
                onClick = {
                    isOpen = false
                    actions.removeFromHistory(record.work.id)
                }
            )
        }
    }
}
