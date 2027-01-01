package me.yu7400ki.koton.aozora.ui

import androidx.annotation.DrawableRes
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlinx.coroutines.launch
import me.yu7400ki.koton.aozora.R
import me.yu7400ki.koton.aozora.catalog.AUTHOR
import me.yu7400ki.koton.aozora.catalog.Catalog
import me.yu7400ki.koton.aozora.catalog.Contribution
import me.yu7400ki.koton.aozora.catalog.FilteredWorks
import me.yu7400ki.koton.aozora.catalog.Genre
import me.yu7400ki.koton.aozora.catalog.Person
import me.yu7400ki.koton.aozora.catalog.SeriesRow
import me.yu7400ki.koton.aozora.catalog.SingleRow
import me.yu7400ki.koton.aozora.catalog.TRANSLATOR
import me.yu7400ki.koton.aozora.catalog.Work
import me.yu7400ki.koton.aozora.catalog.WorkRow
import me.yu7400ki.koton.aozora.catalog.workCount
import me.yu7400ki.koton.aozora.library.Record
import me.yu7400ki.koton.aozora.library.Settings
import me.yu7400ki.koton.aozora.library.WorkInfo

/** What the rows of a list leave out, because the list as a whole shows it, and what they add. */
class RowStyle(
    /** The person whose works the list has. */
    val person: Person? = null,
    /** Whether all works are of one series, whose title is over the list. */
    val inSeries: Boolean = false,
    val showsDate: Boolean = false
)

/** A list of works. */
@Composable
fun WorkList(
    list: FilteredWorks,
    catalog: Catalog,
    actions: LibraryActions,
    onOpen: (Screen) -> Unit,
    state: LazyListState = rememberLazyListState(),
    style: RowStyle = RowStyle(),
    /** Whether the works are in the order of their readings, and have headings with their first kana. */
    hasHeadings: Boolean = false,
    /** Whether an index of the kana is at the end of the rows. The [header] of such a list is one item. */
    hasIndex: Boolean = false,
    header: LazyListScope.() -> Unit
) {
    var showsOtherOrthography by rememberSaveable { mutableStateOf(false) }
    var showsWithoutGenre by rememberSaveable { mutableStateOf(false) }
    val items = remember(list, hasHeadings) { if (hasHeadings) withHeadings(list.rows) else list.rows.map(::RowItem) }
    val scope = rememberCoroutineScope()
    val endPadding = if (hasIndex) KanaIndexWidth else 0.dp
    Box(Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize(), state, contentPadding = listPadding()) {
            header()
            items(items, key = { it.key }, contentType = { it::class }) { item ->
                when (item) {
                    is HeadingItem -> KanaHeading(item.kana)

                    is RowItem ->
                        WorkRowItem(item.row, catalog, actions, onOpen, style, Modifier.padding(end = endPadding))
                }
            }

            fun hiddenWorks(name: String, action: String, rows: List<WorkRow>, shown: Boolean, onShow: () -> Unit) {
                if (rows.isEmpty()) return
                if (!shown) {
                    item(name) {
                        TextButton(onShow, Modifier.padding(horizontal = 4.dp, vertical = 8.dp)) { Text(action) }
                    }
                } else {
                    item(name) { Heading(name, Modifier.padding(start = 16.dp, top = 24.dp, bottom = 8.dp)) }
                    items(rows, key = { "$name/${it.id}" }, contentType = { RowItem::class }) { row ->
                        WorkRowItem(row, catalog, actions, onOpen, style, Modifier.padding(end = endPadding))
                    }
                }
            }
            hiddenWorks(
                "その他の文字遣い",
                "その他の文字遣いの ${list.otherOrthography.workCount} 作品を表示",
                list.otherOrthography,
                showsOtherOrthography
            ) { showsOtherOrthography = true }
            hiddenWorks(
                "分類のない作品",
                "分類のない ${list.withoutGenre.workCount} 作品を表示",
                list.withoutGenre,
                showsWithoutGenre
            ) { showsWithoutGenre = true }
        }
        if (hasIndex) {
            KanaIndex(
                onSelect = { kana ->
                    val index = items.indexOfFirst { it is HeadingItem && it.kana >= "$kana" }
                    if (index >= 0) scope.launch { state.scrollToItem(1 + index) }
                },
                modifier = Modifier.align(Alignment.CenterEnd)
            )
        }
    }
}

private sealed interface ListItem {
    val key: String
}

private class HeadingItem(val kana: String) : ListItem {
    override val key get() = "heading/$kana"
}

private class RowItem(val row: WorkRow) : ListItem {
    override val key get() = row.id
}

private fun withHeadings(rows: List<WorkRow>): List<ListItem> =
    rows.groupBy { kanaHeading(it.sortReading) }.flatMap { (kana, rows) ->
        listOf(HeadingItem(kana)) +
            rows.map(::RowItem)
    }

@Composable
fun KanaHeading(kana: String) {
    Text(
        kana,
        Modifier.padding(start = 16.dp, top = 16.dp, bottom = 4.dp).semantics { heading() },
        color = MaterialTheme.colorScheme.primary,
        style = MaterialTheme.typography.titleSmallEmphasized
    )
}

/** The row of a work or of a series. */
@Composable
fun WorkRowItem(
    row: WorkRow,
    catalog: Catalog,
    actions: LibraryActions,
    onOpen: (Screen) -> Unit,
    style: RowStyle = RowStyle(),
    modifier: Modifier = Modifier
) {
    when (row) {
        is SeriesRow ->
            ListRow(
                title = row.series.title,
                modifier = modifier,
                onClick = { onOpen(Screen(ScreenKind.Series, row.series.title)) },
                details =
                    listOf(row.series.author?.takeIf { it != style.person }?.name.orEmpty(), "${row.count} 作品"),
                trailing = { RowIcon(R.drawable.icon_chevron) }
            )

        is SingleRow -> {
            val work = row.work
            val people = catalog.creditsOf(work).filter { it.person != style.person }.mapNotNull { it.label }
            val record = actions.recordOf(work.id)
            val isElsewhere = work.textUrl == null
            ListRow(
                title = if (style.inSeries) work.subtitle else work.title,
                subtitle = if (style.inSeries) "" else work.subtitle,
                modifier = modifier,
                onClick = { onOpen(Screen(ScreenKind.Work, work.id)) },
                details =
                    listOf(
                        people.joinToString("・"),
                        if (style.showsDate) shortDate(LocalDate.parse(work.published)) else ""
                    ),
                tags =
                    listOfNotNull(
                        work.orthographyLabel.takeIf { !work.isModern },
                        COPYRIGHTED.takeIf { work.isCopyrighted }
                    ),
                states = listOfNotNull(record?.readingState, OPENS_BROWSER.takeIf { isElsewhere }),
                trailing = {
                    record?.let { ReadingState(it) }
                    if (isElsewhere) RowIcon(R.drawable.icon_browser, OPENS_BROWSER)
                }
            ) {
                IconButton({ actions.toggleShelf(WorkInfo(work, catalog)) }) {
                    ShelfIcon(work.title, actions.isOnShelf(work.id))
                }
            }
        }
    }
}

/** How much of a work the user has read. A work that was not opened shows nothing. */
@Composable
fun ReadingState(record: Record) {
    val place = record.place
    if (place != null) {
        Text(percentOf(place), style = MaterialTheme.typography.labelLarge)
    } else if (record.isFinished) {
        RowIcon(R.drawable.icon_check, record.readingState)
    }
}

/** What [ReadingState] shows in words, or null when it shows nothing. */
val Record.readingState: String? get() = place?.let(::percentOf) ?: "読み終えた作品".takeIf { isFinished }

internal const val COPYRIGHTED = "著作権あり"
private const val OPENS_BROWSER = "本文をブラウザで開く"

/**
 * Returns the name of a row with [texts] for a screen reader. Without a name of its own, a row loses each of its texts
 * that is scrolled out of the screen.
 */
fun spokenName(vararg texts: String?): String = texts.filterNot { it.isNullOrEmpty() }.joinToString("、")

/** The icon of the button that puts the work with [title] on the shelf, or takes it from there. */
@Composable
fun ShelfIcon(title: String, isOnShelf: Boolean, modifier: Modifier = Modifier) {
    Icon(
        painterResource(if (isOnShelf) R.drawable.icon_shelved else R.drawable.icon_shelve),
        contentDescription = if (isOnShelf) "${title}を本棚から削除" else "${title}を本棚に追加",
        modifier = modifier
    )
}

/**
 * A row that opens a screen, with a [title], and smaller [details] and [tags] below it. An [action] is a button of its
 * own at the end.
 *
 * @param states what [trailing] shows, in words.
 */
@Composable
fun ListRow(
    title: String,
    modifier: Modifier = Modifier,
    subtitle: String = "",
    onClick: () -> Unit,
    details: List<String> = emptyList(),
    tags: List<String> = emptyList(),
    states: List<String> = emptyList(),
    trailing: @Composable () -> Unit = {},
    action: (@Composable () -> Unit)? = null
) {
    val name = spokenName(title, subtitle, *(details + tags + states).toTypedArray())
    Row(
        Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .semantics { contentDescription = name }
            .then(modifier)
            .heightIn(min = 56.dp)
            // The icon of a button stands inside of its 48 dp.
            .padding(start = 16.dp, end = if (action == null) 16.dp else 4.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(Modifier.weight(1f).padding(top = 8.dp, end = 12.dp, bottom = 8.dp)) {
            Text(title, style = MaterialTheme.typography.titleMediumEmphasized)
            if (subtitle.isNotEmpty()) Text(subtitle, style = MaterialTheme.typography.bodyMedium)
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
                itemVerticalAlignment = Alignment.CenterVertically
            ) {
                Detail(*details.toTypedArray())
                for (tag in tags) Tag(tag)
            }
        }
        trailing()
        action?.invoke()
    }
}

/** Shows the [texts] that are not empty side by side. */
@Composable
fun Detail(vararg texts: String, modifier: Modifier = Modifier) {
    val text = texts.filter { it.isNotEmpty() }.joinToString("\u3000")
    if (text.isEmpty()) return
    Text(text, modifier, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
}

@Composable
fun RowIcon(@DrawableRes icon: Int, description: String? = null) {
    Icon(
        painterResource(icon),
        contentDescription = description,
        modifier = Modifier.size(20.dp),
        tint = MaterialTheme.colorScheme.onSurfaceVariant
    )
}

/** The person as a row shows it, or null for the roles that only the screen of the work has. */
val Contribution.label: String?
    get() =
        when (role) {
            AUTHOR -> person.name
            TRANSLATOR -> "${person.name} 訳"
            else -> null
        }

val Work.orthographyLabel get() = if (orthography == "その他") "その他の文字遣い" else orthography

/** Returns the date without the year if it is the present one. */
fun shortDate(day: LocalDate): String = formatDate(day, if (day.year == LocalDate.now().year) "M月d日" else "y年M月d日")

fun formatDate(day: LocalDate, pattern: String = "y年M月d日"): String =
    day.format(DateTimeFormatter.ofPattern(pattern, Locale.JAPAN))

/** The filters of a list. The menu of the genres is there only with [onGenre]. */
@Composable
fun WorkFilters(
    settings: Settings,
    savedOnly: Boolean,
    onSavedOnly: (Boolean) -> Unit,
    genre: Genre? = null,
    onGenre: ((Genre?) -> Unit)? = null,
    modifier: Modifier = Modifier
) {
    FlowRow(modifier, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        FilterChip(
            selected = settings.modernOnly,
            onClick = { settings.modernOnly = !settings.modernOnly },
            label = { Text("新字新仮名") },
            leadingIcon = checkIcon(settings.modernOnly)
        )
        FilterChip(
            selected = savedOnly,
            onClick = { onSavedOnly(!savedOnly) },
            label = { Text("保存済み") },
            leadingIcon = checkIcon(savedOnly)
        )
        if (onGenre != null) GenreFilter(genre, onGenre)
    }
}

@Composable
private fun GenreFilter(genre: Genre?, onGenre: (Genre?) -> Unit) {
    var isOpen by remember { mutableStateOf(false) }
    Box {
        FilterChip(
            selected = genre != null,
            onClick = { isOpen = true },
            label = { Text(genre?.label ?: "分類") },
            leadingIcon = checkIcon(genre != null),
            trailingIcon = { Icon(painterResource(R.drawable.icon_dropdown), contentDescription = null) }
        )
        DropdownMenu(isOpen, onDismissRequest = { isOpen = false }) {
            for (choice in listOf(null) + Genre.entries) {
                DropdownMenuItem(
                    text = { Text(choice?.label ?: "すべての分類") },
                    onClick = {
                        isOpen = false
                        onGenre(choice)
                    },
                    modifier =
                        Modifier.semantics {
                            role = Role.RadioButton
                            selected = choice == genre
                        },
                    trailingIcon = checkIcon(choice == genre)
                )
            }
        }
    }
}

private fun checkIcon(shown: Boolean): (@Composable () -> Unit)? =
    if (shown) ({ Icon(painterResource(R.drawable.icon_check), contentDescription = null) }) else null
