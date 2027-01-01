package me.yu7400ki.koton.aozora.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.FontSpec
import me.yu7400ki.koton.aozora.R
import me.yu7400ki.koton.aozora.library.Record
import me.yu7400ki.koton.aozora.library.ShelfWorks
import me.yu7400ki.koton.aozora.library.WorkInfo
import me.yu7400ki.koton.aozora.text.bookFonts

private val GAP = 12.dp
private const val UNSAVED = "本文未保存"

/**
 * The work to go on with, and the works on the shelf as books.
 *
 * @param hasUnwrittenChanges whether the app could not save the last changes to the library.
 * @param isUnsaved returns whether the app still has to save the text of a work.
 */
@Composable
fun ShelfScreen(
    works: ShelfWorks,
    hasUnwrittenChanges: Boolean,
    isUnsaved: (WorkInfo) -> Boolean,
    onOpen: (Screen) -> Unit,
    onRead: (WorkInfo) -> Unit,
    onDiscover: () -> Unit
) {
    val context = LocalContext.current
    val font = remember(context) { bookFonts(context) }
    val sections = listOf("読み始めた作品" to works.started, "未読" to works.unread, "読み終えた作品" to works.finished)
    val insets = WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Top)
    Column(Modifier.windowInsetsPadding(insets)) {
        if (hasUnwrittenChanges) UnwrittenChanges()
        if (works.current == null && sections.all { it.second.isEmpty() }) {
            ShelfTitle(onOpen, Modifier.padding(horizontal = 16.dp))
            EmptyScreen(onDiscover)
            return
        }
        val minWidth = 104.dp * LocalDensity.current.fontScale.coerceIn(1f, 1.5f)
        BoxWithConstraints {
            val columns = ((maxWidth - 32.dp + GAP) / (minWidth + GAP)).toInt().coerceAtLeast(1)
            val coverWidth = (maxWidth - 32.dp + GAP) / columns - GAP
            LazyVerticalGrid(
                GridCells.Fixed(columns),
                contentPadding = PaddingValues(16.dp, 0.dp, 16.dp, 16.dp + listPadding().calculateBottomPadding()),
                horizontalArrangement = Arrangement.spacedBy(GAP),
                verticalArrangement = Arrangement.spacedBy(GAP)
            ) {
                fullWidth { ShelfTitle(onOpen) }
                works.current?.let { fullWidth { CurrentWork(it, font, onOpen, onRead) } }
                for ((name, records) in sections) {
                    if (records.isEmpty()) continue
                    fullWidth { Heading(name, Modifier.padding(top = 12.dp)) }
                    items(records, key = { it.work.id }, contentType = { Record::class }) {
                        ShelfWork(it, font, coverWidth, isUnsaved(it.work)) {
                            onOpen(Screen(ScreenKind.Work, it.work.id))
                        }
                    }
                }
            }
        }
    }
}

private fun LazyGridScope.fullWidth(content: @Composable () -> Unit) =
    item(span = { GridItemSpan(maxLineSpan) }) { content() }

@Composable
private fun UnwrittenChanges() {
    Surface(
        Modifier.padding(16.dp, 8.dp).fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
        shape = RoundedCornerShape(16.dp),
        color = MaterialTheme.colorScheme.errorContainer
    ) {
        Text(
            "本棚と履歴の変更を保存できません。端末の空き容量を確認してください",
            Modifier.padding(16.dp, 12.dp),
            style = MaterialTheme.typography.bodyMedium
        )
    }
}

@Composable
private fun ShelfTitle(onOpen: (Screen) -> Unit, modifier: Modifier = Modifier) {
    TabTitle("本棚", modifier) {
        IconButton({ onOpen(Screen(ScreenKind.Settings)) }) {
            Icon(painterResource(R.drawable.icon_settings), contentDescription = "設定")
        }
    }
}

@Composable
private fun CurrentWork(record: Record, font: FontSpec, onOpen: (Screen) -> Unit, onRead: (WorkInfo) -> Unit) {
    val work = record.work
    Surface(
        onClick = { onOpen(Screen(ScreenKind.Work, work.id)) },
        // The grid gives its items a fixed width.
        modifier =
            Modifier
                .wrapContentWidth(Alignment.Start)
                .widthIn(max = 600.dp)
                .semantics { contentDescription = spokenName(work.title, work.subtitle, work.authors) },
        shape = RoundedCornerShape(28.dp),
        color = MaterialTheme.colorScheme.surfaceContainerHigh
    ) {
        BoxWithConstraints(Modifier.padding(16.dp)) {
            val button = @Composable { ReadButton(record, Modifier.fillMaxWidth()) { onRead(work) } }
            val hasSpaceBesideCover = maxWidth - 104.dp - 16.dp >= readButtonWidth()
            Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    Cover(work, font, 104.dp)
                    Column(
                        Modifier.weight(1f).heightIn(min = 104.dp * 148 / 105),
                        verticalArrangement = Arrangement.SpaceBetween
                    ) {
                        Column(Modifier.padding(bottom = 8.dp)) {
                            Text(
                                work.title,
                                overflow = TextOverflow.Ellipsis,
                                maxLines = 3,
                                style = MaterialTheme.typography.titleLargeEmphasized
                            )
                            if (work.subtitle.isNotEmpty()) {
                                Text(
                                    work.subtitle,
                                    overflow = TextOverflow.Ellipsis,
                                    maxLines = 2,
                                    style = MaterialTheme.typography.bodyMedium
                                )
                            }
                            Detail(work.authors)
                        }
                        if (hasSpaceBesideCover) button()
                    }
                }
                if (!hasSpaceBesideCover) button()
            }
        }
    }
}

@Composable
private fun ShelfWork(record: Record, font: FontSpec, width: Dp, isUnsaved: Boolean, onClick: () -> Unit) {
    val work = record.work
    val title = "${work.title} ${work.subtitle}".trim()
    val part = record.place?.let(::percentOf)
    val name = spokenName(title, work.authors, part, UNSAVED.takeIf { isUnsaved })
    Column(Modifier.clickable(onClick = onClick).semantics { contentDescription = name }) {
        Cover(work, font, width)
        Text(
            title,
            Modifier.padding(top = 6.dp),
            overflow = TextOverflow.Ellipsis,
            maxLines = 2,
            style = MaterialTheme.typography.titleSmallEmphasized
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            if (part != null) Detail(part)
            if (isUnsaved) RowIcon(R.drawable.icon_cloud_off, UNSAVED)
        }
    }
}
