package me.yu7400ki.koton.aozora.ui

import androidx.annotation.DrawableRes
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import me.yu7400ki.koton.aozora.R
import me.yu7400ki.koton.aozora.catalog.AUTHOR
import me.yu7400ki.koton.aozora.catalog.Catalog
import me.yu7400ki.koton.aozora.catalog.Genre
import me.yu7400ki.koton.aozora.catalog.TRANSLATOR
import me.yu7400ki.koton.aozora.catalog.Work
import me.yu7400ki.koton.aozora.library.Library
import me.yu7400ki.koton.aozora.library.WorkInfo
import me.yu7400ki.koton.aozora.reader.BookmarkSheet

/**
 * The work with [id] and its bibliography.
 *
 * @param library the library, or null while it is read.
 * @param onRead opens the reader, at the bookmark with the ID if there is one.
 */
@Composable
fun WorkScreen(
    catalog: Catalog?,
    id: String,
    library: Library?,
    onOpen: (Screen) -> Unit,
    onRead: (WorkInfo, bookmarkId: Long?) -> Unit,
    onBack: () -> Unit
) {
    val work = catalog?.work(id)
    val uris = LocalUriHandler.current
    val state = rememberLazyListState()
    val isScrolled by remember { derivedStateOf { state.firstVisibleItemIndex > 0 } }
    Column(
        Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal)),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        ScreenBar(work?.title.orEmpty(), isScrolled, onBack) {
            if (work != null) {
                TextButton(onClick = { uris.openUri(work.cardUrl) }) {
                    Text("図書カード")
                    BrowserIcon()
                }
            }
        }
        if (catalog == null) LoadingRows()
        if (catalog == null || work == null) return@Column
        val bookmarks = library?.bookmarksOf(id).orEmpty()
        var showsBookmarks by rememberSaveable { mutableStateOf(false) }
        val sameTitle = remember(work) { catalog.sameTitle(work) }
        LazyColumn(
            Modifier.weight(1f).widthIn(max = 720.dp).fillMaxWidth(),
            state
        ) {
            item { WorkTitle(work) }
            people(work, catalog, onOpen)
            item { WorkTags(work) }
            if (bookmarks.isNotEmpty()) {
                item {
                    ListRow(
                        "しおり",
                        onClick = { showsBookmarks = true },
                        details = { Detail("${bookmarks.size} 件") },
                        trailing = { RowIcon(R.drawable.icon_bookmarks) }
                    )
                }
            }
            if (work.firstAppearance.isNotEmpty()) {
                item { WorkHeading("初出") }
                item { FirstAppearance(work.firstAppearance) }
            }
            item { WorkHeading("底本") }
            item { Bibliography(work) }
            if (sameTitle.isNotEmpty()) {
                item { WorkHeading("同じ題名の作品") }
                items(sameTitle, key = { it.id }) { SameTitleRow(it, catalog, onOpen) }
            }
        }
        if (work.textUrl == null) {
            BottomButton("図書カードを開く", R.drawable.icon_browser) { uris.openUri(work.cardUrl) }
        } else {
            val record = library?.records?.get(id)
            val label =
                when {
                    record?.place != null -> "続きを読む（${percentOf(record.place)}）"
                    record?.isFinished == true -> "最初から読む"
                    else -> "読む"
                }
            BottomButton(label, R.drawable.icon_read, library != null) { onRead(WorkInfo(work, catalog), null) }
        }
        if (showsBookmarks && library != null) {
            BookmarkSheet(
                bookmarks,
                onOpen = {
                    showsBookmarks = false
                    onRead(WorkInfo(work, catalog), it.id)
                },
                onRemove = { library.removeBookmarks(listOf(it)) },
                onClose = { showsBookmarks = false }
            )
        }
    }
}

@Composable
private fun BrowserIcon() {
    Spacer(Modifier.width(ButtonDefaults.IconSpacing))
    Icon(painterResource(R.drawable.icon_browser), contentDescription = null, modifier = Modifier.size(18.dp))
}

@Composable
private fun WorkTitle(work: Work) {
    Column(Modifier.padding(16.dp, 8.dp)) {
        ScreenTitle(work.title)
        if (work.subtitle.isNotEmpty()) Text(work.subtitle, style = MaterialTheme.typography.titleLarge)
        if (work.originalTitle.isNotEmpty()) Detail(work.originalTitle)
    }
}

/** The people of [work], each with the role if it is not that of the author. */
private fun LazyListScope.people(work: Work, catalog: Catalog, onOpen: (Screen) -> Unit) {
    items(catalog.creditsOf(work)) { credit ->
        Row(
            Modifier
                .fillMaxWidth()
                .clickable { onOpen(Screen(ScreenKind.Person, credit.person.id)) }
                .heightIn(min = 48.dp)
                .padding(horizontal = 16.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            if (credit.role != AUTHOR) Detail(credit.role)
            Text(credit.person.name, Modifier.weight(1f, fill = false), style = MaterialTheme.typography.titleMedium)
            RowIcon(R.drawable.icon_chevron)
        }
    }
}

@Composable
private fun WorkTags(work: Work) {
    FlowRow(
        Modifier.padding(16.dp, 8.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
        itemVerticalAlignment = Alignment.CenterVertically
    ) {
        Detail((listOf(work.orthographyLabel) + (work.genres - Genre.None).map { it.label }).joinToString("・"))
        if (work.isCopyrighted) Tag("著作権あり")
    }
}

@Composable
private fun WorkHeading(text: String) {
    Heading(text, Modifier.padding(start = 16.dp, top = 24.dp, end = 16.dp, bottom = 8.dp))
}

/** The places of the first appearance, which are more than 10,000 characters for some works. */
@Composable
private fun FirstAppearance(text: String) {
    var isOpen by rememberSaveable { mutableStateOf(false) }
    var isCut by remember { mutableStateOf(false) }
    Text(
        text,
        Modifier
            .fillMaxWidth()
            .clickable(enabled = isCut || isOpen, onClickLabel = if (isOpen) "2 行に省略" else "全文を表示") { isOpen = !isOpen }
            .padding(16.dp, 4.dp),
        overflow = TextOverflow.Ellipsis,
        maxLines = if (isOpen) Int.MAX_VALUE else 2,
        onTextLayout = { isCut = it.hasVisualOverflow },
        style = MaterialTheme.typography.bodyMedium
    )
}

@Composable
private fun Bibliography(work: Work) {
    val lines =
        work.sources.flatMap { listOf("書名" to it.title, "出版社" to it.publisher) } +
            listOf(
                "入力" to work.typist,
                "校正" to work.proofreader,
                "公開日" to formatDate(LocalDate.parse(work.published))
            )
    val labelWidth = with(LocalDensity.current) { MaterialTheme.typography.bodySmall.fontSize.toDp() * 4 }
    Column(Modifier.padding(horizontal = 16.dp)) {
        for ((label, value) in lines.filter { it.second.isNotEmpty() }) {
            Row(Modifier.padding(vertical = 4.dp).semantics(mergeDescendants = true) {}) {
                Detail(label, modifier = Modifier.width(labelWidth))
                Text(value, style = MaterialTheme.typography.bodyMedium)
            }
        }
    }
}

@Composable
private fun SameTitleRow(work: Work, catalog: Catalog, onOpen: (Screen) -> Unit) {
    ListRow(
        title = work.title,
        subtitle = work.subtitle,
        onClick = { onOpen(Screen(ScreenKind.Work, work.id)) },
        details = {
            val translators = catalog.creditsOf(work).filter { it.role == TRANSLATOR }.mapNotNull { it.label }
            val parts = listOf(work.orthographyLabel) + translators + work.sources.map { it.title }
            Detail(parts.joinToString("・"))
        },
        trailing = { RowIcon(R.drawable.icon_chevron) }
    )
}

/** The button at the bottom for what most users do with the work. */
@Composable
private fun BottomButton(label: String, @DrawableRes icon: Int, isEnabled: Boolean = true, onClick: () -> Unit) {
    Surface(
        color = MaterialTheme.colorScheme.surfaceContainer,
        shape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)
    ) {
        Button(
            onClick = onClick,
            modifier =
                Modifier
                    .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom))
                    .padding(16.dp)
                    .fillMaxWidth()
                    .heightIn(min = 56.dp),
            enabled = isEnabled
        ) {
            Icon(painterResource(icon), contentDescription = null, modifier = Modifier.size(ButtonDefaults.IconSize))
            Spacer(Modifier.width(ButtonDefaults.IconSpacing))
            Text(label, style = MaterialTheme.typography.titleMediumEmphasized)
        }
    }
}
