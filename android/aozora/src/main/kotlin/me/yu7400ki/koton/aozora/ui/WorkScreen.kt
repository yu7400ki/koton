package me.yu7400ki.koton.aozora.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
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
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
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
 * The work with [id] and its bibliography. A work that has left the catalog has what the [library] keeps of it.
 *
 * @param colophonOf returns the end of the saved text of a work, or null if there is none.
 * @param onRead opens the reader, at the bookmark with the ID if there is one.
 */
@Composable
fun WorkScreen(
    catalog: Catalog?,
    id: String,
    library: Library,
    actions: LibraryActions,
    colophonOf: suspend (workId: String) -> List<String>?,
    onOpen: (Screen) -> Unit,
    onRead: (WorkInfo, bookmarkId: Long?) -> Unit,
    onBack: () -> Unit
) {
    val work = catalog?.work(id)
    val record = library.records[id]
    val info = remember(work, record) { if (work != null) WorkInfo(work, catalog) else record?.work }
    val uris = LocalUriHandler.current
    val state = rememberLazyListState()
    val isScrolled by remember { derivedStateOf { state.firstVisibleItemIndex > 0 } }
    Column(
        Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal)),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        ScreenBar(info?.title.orEmpty(), isScrolled, onBack) {
            if (info != null) {
                TextButton(onClick = { uris.openUri(info.cardUrl) }) {
                    Text("図書カード")
                    BrowserIcon()
                }
            }
        }
        if (info == null) {
            if (catalog == null) LoadingRows()
            return@Column
        }
        val bookmarks = library.bookmarksOf(id)
        var showsBookmarks by rememberSaveable { mutableStateOf(false) }
        val sameTitle = remember(work) { work?.let(catalog::sameTitle).orEmpty() }
        val isSaved = id in actions.saved
        val terms by produceState<List<String>?>(null, work, isSaved) {
            value = if (work?.isCopyrighted == true && isSaved) colophonOf(id) else null
        }
        Box(Modifier.weight(1f), contentAlignment = Alignment.TopCenter) {
            LazyColumn(Modifier.widthIn(max = 720.dp).fillMaxSize(), state) {
                item { WorkTitle(info, work?.originalTitle.orEmpty()) }
                if (work != null) {
                    people(work, catalog, onOpen)
                } else {
                    item {
                        Text(info.authors, Modifier.padding(16.dp, 8.dp), style = MaterialTheme.typography.bodyLarge)
                    }
                }
                if (bookmarks.isNotEmpty()) item { BookmarksRow(bookmarks.size) { showsBookmarks = true } }
                item { WorkTags(work, record?.length) }
                if (work != null) {
                    if (work.firstAppearance.isNotEmpty()) {
                        item { WorkHeading("初出") }
                        item { FirstAppearance(work.firstAppearance) }
                    }
                    item { WorkHeading("底本") }
                    item { Bibliography(work) }
                }
                terms?.let { lines ->
                    item { WorkHeading("利用条件") }
                    item {
                        Text(
                            lines.joinToString("\n"),
                            Modifier.padding(horizontal = 16.dp),
                            style = MaterialTheme.typography.bodyMedium
                        )
                    }
                }
                if (sameTitle.isNotEmpty() && catalog != null) {
                    item { WorkHeading("同じ題名の作品") }
                    items(sameTitle, key = { it.id }) { SameTitleRow(it, catalog, onOpen) }
                }
            }
            SnackbarHost(actions.messages, Modifier.align(Alignment.BottomCenter))
        }
        BottomBar(info.title, record?.shelvedAt != null, onToggleShelf = { actions.toggleShelf(info) }) { modifier ->
            if (info.textUrl == null) {
                CardButton(modifier) { uris.openUri(info.cardUrl) }
            } else {
                ReadButton(record, modifier, StartShape) { onRead(info, null) }
            }
        }
        if (showsBookmarks) {
            BookmarkSheet(
                bookmarks,
                onOpen = {
                    showsBookmarks = false
                    onRead(info, it.id)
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
private fun WorkTitle(work: WorkInfo, originalTitle: String) {
    Column(Modifier.padding(16.dp, 8.dp)) {
        ScreenTitle(work.title)
        if (work.subtitle.isNotEmpty()) Text(work.subtitle, style = MaterialTheme.typography.titleLarge)
        Detail(originalTitle)
    }
}

@Composable
private fun BookmarksRow(count: Int, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(onClick = onClick).heightIn(min = 48.dp).padding(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Icon(painterResource(R.drawable.icon_bookmarks), contentDescription = null)
        Text("しおり", Modifier.weight(1f), style = MaterialTheme.typography.titleMediumEmphasized)
        Detail("$count 件")
        RowIcon(R.drawable.icon_chevron)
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
            Text(credit.person.name, Modifier.weight(1f, fill = false), style = MaterialTheme.typography.bodyLarge)
            RowIcon(R.drawable.icon_chevron)
        }
    }
}

@Composable
private fun WorkTags(work: Work?, length: Int?) {
    FlowRow(
        Modifier.padding(16.dp, 8.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
        itemVerticalAlignment = Alignment.CenterVertically
    ) {
        val genres = work?.genres.orEmpty() - Genre.None
        val parts = listOf(work?.orthographyLabel) + genres.map { it.label } + length?.let(::lengthLabel)
        Detail(parts.filterNotNull().joinToString("・"))
        if (work?.isCopyrighted == true) Tag("著作権あり")
    }
}

/** Returns the number of characters with one or two digits that count, such as 約 1.2 万字. */
internal fun lengthLabel(length: Int): String {
    val unit = if (length < 1_000) {
        10
    } else if (length < 100_000) {
        1_000
    } else {
        10_000
    }
    val rounded = ((length + unit / 2) / unit * unit).coerceAtLeast(unit)
    val number = if (rounded < 10_000) "$rounded " else "${"${rounded / 10_000.0}".removeSuffix(".0")} 万"
    return "約 ${number}字"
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
            .clickable(enabled = isCut || isOpen, onClickLabel = if (isOpen) "折りたたむ" else "全文を表示") { isOpen = !isOpen }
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
            if (work.isCopyrighted) Tag("著作権あり")
        },
        trailing = { RowIcon(R.drawable.icon_chevron) }
    )
}

private val StartShape = RoundedCornerShape(topStart = 28.dp, topEnd = 8.dp, bottomEnd = 8.dp, bottomStart = 28.dp)
private val EndShape = RoundedCornerShape(topStart = 8.dp, topEnd = 28.dp, bottomEnd = 28.dp, bottomStart = 8.dp)

/** What most users do with the work with [title]: the [mainButton], and the button for the shelf beside it. */
@Composable
private fun BottomBar(
    title: String,
    isOnShelf: Boolean,
    onToggleShelf: () -> Unit,
    mainButton: @Composable (Modifier) -> Unit
) {
    Surface(
        color = MaterialTheme.colorScheme.surfaceContainer,
        shape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)
    ) {
        Row(
            Modifier
                .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom))
                .padding(16.dp)
                .height(IntrinsicSize.Min),
            horizontalArrangement = Arrangement.spacedBy(4.dp)
        ) {
            mainButton(Modifier.weight(1f).fillMaxHeight())
            FilledTonalButton(
                onToggleShelf,
                Modifier.width(64.dp).fillMaxHeight(),
                shape = EndShape,
                contentPadding = PaddingValues()
            ) { ShelfIcon(title, isOnShelf) }
        }
    }
}

@Composable
private fun CardButton(modifier: Modifier, onClick: () -> Unit) {
    Button(onClick, modifier.heightIn(min = 56.dp), shape = StartShape) {
        Text("図書カードを開く", style = MaterialTheme.typography.titleMediumEmphasized)
        BrowserIcon()
    }
}
