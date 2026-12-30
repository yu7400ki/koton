package me.yu7400ki.koton.sample

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.withContext
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.LineAdjustment
import me.yu7400ki.koton.NotePlacement
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextAlignment
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.compose.DocumentReader
import me.yu7400ki.koton.compose.EdgeBar
import me.yu7400ki.koton.compose.ObscuredEdges
import me.yu7400ki.koton.compose.ReaderColors
import me.yu7400ki.koton.compose.ReaderDefaults
import me.yu7400ki.koton.compose.ReaderMode
import me.yu7400ki.koton.compose.ReaderStyle
import me.yu7400ki.koton.compose.SelectionMenuItem
import me.yu7400ki.koton.compose.rememberDocumentReaderState
import me.yu7400ki.koton.compose.rememberReaderSelection

private enum class Panel(val label: String) {
    Contents("目次"),
    Search("検索"),
    Style("文字と表示")
}

private val highlight = Color(0x80FFC107)

/** Loads the chapter of [record], and then shows it. */
@Composable
fun NovelReader(
    record: ReadingRecord,
    style: ReaderStyle,
    onStyleChange: (ReaderStyle) -> Unit,
    colors: ReaderColors,
    onClose: () -> Unit
) {
    val context = LocalContext.current
    val chapter = chapters[record.chapter]
    val loaded by produceState<Pair<NovelChapter, Document>?>(null, chapter) {
        value = chapter to withContext(Dispatchers.IO) { chapter.load(context) }
    }
    val document = loaded?.takeIf { it.first == chapter }?.second ?: return
    NovelReader(record, document, style, onStyleChange, colors, onClose)
}

@Composable
private fun NovelReader(
    record: ReadingRecord,
    document: Document,
    style: ReaderStyle,
    onStyleChange: (ReaderStyle) -> Unit,
    colors: ReaderColors,
    onClose: () -> Unit
) {
    val index = record.chapter
    val state =
        rememberDocumentReaderState(chapters[index].id, record.positions[index] ?: TextPosition.Start)
    LaunchedEffect(state) {
        snapshotFlow { state.settled }.filterNotNull().collect { record.positions[index] = it.position }
    }
    var showsControls by rememberSaveable { mutableStateOf(true) }
    var panel by rememberSaveable { mutableStateOf<Panel?>(null) }
    val query = rememberTextFieldState()
    val hits = remember(document, query.text) { document.search(query.text.toString()) }
    val density = LocalDensity.current
    var topHeight by rememberSaveable { mutableIntStateOf(0) }
    var bottomHeight by rememberSaveable { mutableIntStateOf(0) }
    val footHeight = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding() + 28.dp

    fun open(bookmark: Bookmark) {
        if (bookmark.chapter == index) {
            state.requestScrollTo(bookmark.position)
        } else {
            record.positions[bookmark.chapter] = bookmark.position
            record.chapter = bookmark.chapter
        }
    }

    Box(Modifier.fillMaxSize()) {
        DocumentReader(
            document = document,
            font = FontSource.system("serif"),
            state = state,
            selection = rememberReaderSelection(),
            style = style,
            colors = colors,
            obscuredEdges = {
                with(density) {
                    ObscuredEdges(
                        top = EdgeBar(topHeight.toDp(), showsControls),
                        bottom = EdgeBar(bottomHeight.toDp(), showsControls),
                        foot = footHeight
                    )
                }
            },
            onCenterTap = {
                showsControls = !showsControls
                panel = null
            },
            drawBehindText = { text ->
                for (rect in hits.flatMap(text::rects)) drawRect(highlight, rect.topLeft, rect.size)
            },
            selectionMenu = { selected ->
                val search =
                    SelectionMenuItem("検索") {
                        query.setTextAndPlaceCursorAtEnd(it.text)
                        it.clear()
                        showsControls = true
                        panel = Panel.Search
                    }
                ReaderDefaults.SelectionMenu(selected, listOf(search))
            },
            end = {
                val next = (index + 1) % chapters.size
                Box(Modifier.fillMaxSize().heightIn(min = 160.dp), contentAlignment = Alignment.Center) {
                    LabelButton("「${chapters[next].title}」を読む", colors) { open(Bookmark(next, TextPosition.Start)) }
                }
            }
        )
        FootLine(state, footHeight, scrolls = style.mode == ReaderMode.HorizontalScroll, colors)
        AnimatedVisibility(showsControls, enter = slideInVertically { -it }, exit = slideOutVertically { -it }) {
            FlowRow(
                Modifier.onSizeChanged { topHeight = it.height }.bar(colors, WindowInsetsSides.Top),
                itemVerticalAlignment = Alignment.CenterVertically
            ) {
                LabelButton("閉じる", colors, onClick = onClose)
                BasicText(chapters[index].title, Modifier.weight(1f), style = labelStyle(colors.text))
                state.progress?.let { BasicText("${it.percent}%", Modifier.padding(12.dp), labelStyle(colors.text)) }
            }
        }
        AnimatedVisibility(
            showsControls,
            Modifier.align(Alignment.BottomCenter),
            enter = slideInVertically { it },
            exit = slideOutVertically { it }
        ) {
            Column(
                Modifier.onSizeChanged { bottomHeight = it.height }.imePadding().bar(colors, WindowInsetsSides.Bottom)
            ) {
                Box(Modifier.heightIn(max = 320.dp).verticalScroll(rememberScrollState())) {
                    when (panel) {
                        Panel.Contents -> Contents(record, colors, ::open)
                        Panel.Search -> Search(query, hits, state.position, colors, state::requestScrollTo)
                        Panel.Style -> StyleSettings(style, onStyleChange, colors)
                        null -> Unit
                    }
                }
                FlowRow {
                    for (entry in Panel.entries) {
                        LabelButton(entry.label, colors) { panel = entry.takeIf { it != panel } }
                    }
                    val bookmark = Bookmark(index, state.position)
                    if (bookmark in record.bookmarks) {
                        LabelButton("しおりを外す", colors) { record.bookmarks -= bookmark }
                    } else {
                        LabelButton("しおりを挟む", colors) { record.bookmarks += bookmark }
                    }
                }
            }
        }
    }
}

@Composable
private fun Modifier.bar(colors: ReaderColors, side: WindowInsetsSides): Modifier = fillMaxWidth()
    .background(colors.background)
    .border(1.dp, colors.text.copy(alpha = 0.3f))
    .windowInsetsPadding(WindowInsets.safeDrawing.only(side + WindowInsetsSides.Horizontal))
    .padding(horizontal = 4.dp)

@Composable
private fun Contents(record: ReadingRecord, colors: ReaderColors, onOpen: (Bookmark) -> Unit) {
    val context = LocalContext.current
    val documents by produceState(emptyMap<Int, Document>()) {
        val marked = record.bookmarks.map { it.chapter }.distinct()
        value = withContext(Dispatchers.IO) { marked.associateWith { chapters[it].load(context) } }
    }
    Column {
        Setting("章", colors) {
            Column {
                for ((index, chapter) in chapters.withIndex()) {
                    val place = Bookmark(index, record.positions[index] ?: TextPosition.Start)
                    LabelButton(chapter.title, colors, Modifier.fillMaxWidth()) { onOpen(place) }
                }
            }
        }
        if (record.bookmarks.isEmpty()) return@Column
        Setting("しおり", colors) {
            Column {
                for (bookmark in record.bookmarks) {
                    val paragraph = documents[bookmark.chapter]?.blockAt(bookmark.position)
                    val text = (paragraph as? Block.Paragraph)?.text?.trim()?.take(20)
                    val label = listOfNotNull(chapters[bookmark.chapter].title, text).joinToString("　")
                    LabelButton(label, colors, Modifier.fillMaxWidth()) { onOpen(bookmark) }
                }
            }
        }
    }
}

@Composable
private fun Search(
    query: TextFieldState,
    hits: List<PositionRange>,
    position: TextPosition,
    colors: ReaderColors,
    onOpen: (TextPosition) -> Unit
) {
    Column {
        BasicTextField(
            query,
            Modifier.fillMaxWidth().padding(8.dp).border(1.dp, colors.text).padding(12.dp)
                .semantics { contentDescription = "検索する文字列" },
            textStyle = labelStyle(colors.text),
            lineLimits = TextFieldLineLimits.SingleLine,
            cursorBrush = SolidColor(colors.text)
        )
        if (query.text.isEmpty()) return@Column
        FlowRow(itemVerticalAlignment = Alignment.CenterVertically) {
            BasicText("${hits.size} 件", Modifier.padding(12.dp), labelStyle(colors.text))
            hits.lastOrNull { it.start < position }?.let { hit ->
                LabelButton("前の一致に移動", colors) { onOpen(hit.start) }
            }
            hits.firstOrNull { it.start > position }?.let { hit ->
                LabelButton("次の一致に移動", colors) { onOpen(hit.start) }
            }
        }
    }
}

private val modes =
    mapOf(
        ReaderMode.VerticalPages to "縦書き",
        ReaderMode.HorizontalPages to "横書き",
        ReaderMode.HorizontalScroll to "スクロール"
    )
private val alignments = mapOf(TextAlignment.Justify to "両端", TextAlignment.Start to "行頭")
private val adjustments = mapOf(LineAdjustment.LeastChange to "バランス", LineAdjustment.ShrinkFirst to "追い込み優先")
private val notePlacements =
    mapOf(
        NotePlacement.PageEnd to "ページの端",
        NotePlacement.AfterParagraph to "段落の後",
        NotePlacement.End to "章末"
    )
private val switches = mapOf(true to "オン", false to "オフ")
private val fontSizes = 12..32 step 2

@Composable
private fun StyleSettings(style: ReaderStyle, onChange: (ReaderStyle) -> Unit, colors: ReaderColors) {
    Column {
        Choice("表示", modes, style.mode, colors) { onChange(style.copy(mode = it)) }
        Setting("文字の大きさ", colors) {
            val size = style.fontSize.value.toInt()
            LabelButton("小さくする", colors) { onChange(style.copy(fontSize = (size - 2).coerceIn(fontSizes).sp)) }
            BasicText("$size", style = labelStyle(colors.text))
            LabelButton("大きくする", colors) { onChange(style.copy(fontSize = (size + 2).coerceIn(fontSizes).sp)) }
        }
        Choice("行のそろえ", alignments, style.alignment, colors) { onChange(style.copy(alignment = it)) }
        Choice("行の調整", adjustments, style.lineAdjustment, colors) { onChange(style.copy(lineAdjustment = it)) }
        Choice("句読点のぶら下げ", switches, style.hangingPunctuation, colors) {
            onChange(style.copy(hangingPunctuation = it))
        }
        Choice("注の位置", notePlacements, style.notePlacement, colors) { onChange(style.copy(notePlacement = it)) }
    }
}

private fun Int.coerceIn(range: IntProgression) = coerceIn(range.first, range.last)
