package me.yu7400ki.koton.aozora.reader

import android.view.WindowInsets.Type
import android.view.WindowInsetsController
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsTopHeight
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import kotlinx.coroutines.flow.filter
import me.yu7400ki.koton.NotePlacement
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.aozora.R
import me.yu7400ki.koton.aozora.library.Library
import me.yu7400ki.koton.aozora.library.ReaderSettings
import me.yu7400ki.koton.aozora.library.WorkInfo
import me.yu7400ki.koton.aozora.text.bookFonts
import me.yu7400ki.koton.compose.DocumentReader
import me.yu7400ki.koton.compose.DocumentReaderState
import me.yu7400ki.koton.compose.EdgeBar
import me.yu7400ki.koton.compose.ObscuredEdges
import me.yu7400ki.koton.compose.ReaderMode
import me.yu7400ki.koton.compose.ReaderStatus
import me.yu7400ki.koton.compose.ReaderStyle
import me.yu7400ki.koton.compose.rememberDocumentReaderState
import me.yu7400ki.koton.compose.rememberReaderSelection

/** What is open above the text. */
private enum class Sheet { Contents, Bookmarks, Search, Display }

/**
 * Shows the text of [book] from [start] on, and keeps the place of the user in the [library].
 *
 * @param mode the mode that [book] is made for. That of [chosen] can already be the next one.
 * @param isSlow whether the user already waits for the text for longer than most works take.
 */
@Composable
internal fun BookReader(
    book: OpenedBook,
    start: TextPosition,
    library: Library,
    mode: ReaderMode,
    chosen: ReaderSettings,
    onChange: (ReaderSettings) -> Unit,
    hasScreenReader: Boolean,
    isSlow: Boolean,
    next: WorkInfo?,
    onReadNext: () -> Unit,
    onBack: () -> Unit
) {
    // Saved positions belong to one version of the text.
    val state = rememberDocumentReaderState("${book.work.id} ${book.text.version}", start)
    val reading = remember(state, library) { Reading(state, library, book) }
    val document = book.book.document
    val pinch = remember { FontSizePinch() }
    val settings = chosen.copy(mode = mode, fontSize = pinch.size ?: chosen.fontSize)
    val colors = settings.pageColor.readerColors
    val isVertical = settings.mode == ReaderMode.VerticalPages
    var showsControls by rememberSaveable { mutableStateOf(false) }
    var sheet by rememberSaveable { mutableStateOf<Sheet?>(null) }
    var topHeight by rememberSaveable { mutableIntStateOf(0) }
    var panelHeight by rememberSaveable { mutableIntStateOf(0) }
    val foot = footLineHeight()
    val headlines =
        remember(book) { document.headlines().filterNot { book.book.hasTitle && it.position.block == 0 } }
    val query = rememberTextFieldState()
    val selection = rememberReaderSelection()

    KeepsPlace(reading) { showsControls = false }
    val hasText = state.status == ReaderStatus.Ready
    // A work that is shown at once is at its end from the start, and has no other place for the controls.
    val isAtEnd = state.isAtEnd && state.progress?.stopCount != 1
    val areControlsShown = sheet == null && (showsControls || hasScreenReader)
    val showsTopBar = areControlsShown || (!hasText && isSlow)
    val showsPanel = areControlsShown && hasText && !isAtEnd
    StatusBar(isHidden = hasText && !isAtEnd && !showsTopBar)
    LaunchedEffect(state, areControlsShown) {
        // The keys go back to the text from a control that is gone.
        if (!areControlsShown) state.requestFocus()
    }

    val controls = MaterialTheme.colorScheme
    val density = LocalDensity.current
    val context = LocalContext.current
    val fontSize = chosen.fontSizeFor(density.fontScale)
    val pinches =
        if (chosen.pinchesFontSize) {
            // The swipes of two fingers are those of the text with a screen reader.
            val canStart = { hasText && !isAtEnd && !hasScreenReader }
            Modifier.pinchesFontSize(pinch, fontSize, selection, canStart) { onChange(chosen.copy(fontSize = it)) }
        } else {
            Modifier
        }
    Box(
        Modifier
            .fillMaxSize()
            .onSizeChanged { reading.viewHeight = it.height - with(density) { foot.toPx() } }
            .keepsScreenOn(chosen.keepsScreenOn && hasText && !isAtEnd) { listOf(state.position, chosen, sheet) }
    ) {
        DocumentReader(
            document = document,
            font = remember(context, settings.isSerif) { bookFonts(context, settings.isSerif) },
            modifier = pinches,
            state = state,
            selection = selection,
            style = readerStyle(settings),
            colors = colors,
            framePolicy = BookFramePolicy(settings.margins, footTextHeight()),
            obscuredEdges = {
                with(density) {
                    ObscuredEdges(
                        top = EdgeBar(topHeight.toDp(), showsTopBar),
                        bottom = EdgeBar(panelHeight.toDp(), showsPanel),
                        // The controls stay over the text for a screen reader.
                        foot = if (hasScreenReader) maxOf(foot, panelHeight.toDp()) else foot
                    )
                }
            },
            onCenterTap = { showsControls = !showsControls }.takeIf { !hasScreenReader },
            drawBehindText = { drawMarks(it, reading, controls.primary) },
            image = { BookImage(book, image, colors) },
            pageOverlay = { page ->
                val layout = state.layout
                if (reading.bookmarks.any { layout?.pageOf(it.place.position) == page }) PageRibbon()
                PageFoot(page, state, colors)
            },
            end = { EndPage(book.book.colophon, next, colors.text, onReadNext, onBack) }
        )
        if (settings.mode == ReaderMode.HorizontalScroll) ScrollFoot(reading, foot, colors)
        pinch.size?.let { PinchedSize(it, Modifier.align(Alignment.Center)) }
        StatusBarBackground(colors.background)
        ReaderTopBar(
            showsTopBar,
            book.work,
            hasBookmark = if (hasText && !isAtEnd) reading.shownBookmarks.isNotEmpty() else null,
            reading::toggleBookmark,
            onBack
        ) { topHeight = it }
        ReaderPanel(
            showsPanel,
            state.progress,
            reading.isScrolled,
            isVertical,
            reading::readPartAt,
            colors.background,
            listOfNotNull(
                ReaderAction("目次", R.drawable.icon_contents) { sheet = Sheet.Contents }
                    .takeIf { headlines.isNotEmpty() },
                ReaderAction("しおり", R.drawable.icon_bookmarks) { sheet = Sheet.Bookmarks }
                    .takeIf { reading.bookmarks.isNotEmpty() },
                ReaderAction("本文を検索", R.drawable.icon_search) { sheet = Sheet.Search },
                ReaderAction("表示", R.drawable.icon_display) { sheet = Sheet.Display }
            ),
            reading::goToStop
        ) { panelHeight = it }
    }
    // The controls are out of the way of the text that the user has chosen.
    val close = { sheet = null }
    val closeAll = {
        sheet = null
        showsControls = false
    }
    when (sheet) {
        Sheet.Contents ->
            ContentsSheet(headlines, state.position, onOpen = {
                reading.goTo(it)
                closeAll()
            }, close)

        Sheet.Bookmarks ->
            BookmarkSheet(library, book.work.id, hidesStatusBar = true, onOpen = {
                reading.show(it)
                closeAll()
            }, close)

        Sheet.Search ->
            TextSearch(document, query, onOpen = { place, found ->
                reading.show(place, found)
                closeAll()
            }, close)

        Sheet.Display -> DisplaySheet(chosen, onChange, close)

        null -> Unit
    }
}

/** Returns how the reader lays out the text with [settings]. */
@Composable
internal fun readerStyle(settings: ReaderSettings): ReaderStyle = with(LocalDensity.current) {
    ReaderStyle(
        mode = settings.mode,
        // The size is that of the user, which the font scale of the device does not change.
        fontSize = settings.fontSizeFor(fontScale).dp.toSp(),
        lineHeightRatio = settings.lines.lineHeightRatio(settings.mode == ReaderMode.VerticalPages),
        // A note is the description of a character, which a tap on its mark shows.
        notePlacement = NotePlacement.Hidden
    )
}

/** Saves the places where the text rests, and calls [onMove] when the user starts to move it. */
@Composable
private fun KeepsPlace(reading: Reading, onMove: () -> Unit) {
    val state = reading.state
    LaunchedEffect(reading) { snapshotFlow { state.settled }.collect { reading.takeStop() } }
    LaunchedEffect(reading) {
        snapshotFlow { state.isMovingAway(reading.isScrolled) }.filter { it }.collect { onMove() }
    }
    LifecycleResumeEffect(reading) {
        onPauseOrDispose { reading.rest() }
    }
}

/** Whether the text scrolls, or a page turns to another one. */
private fun DocumentReaderState.isMovingAway(isScrolled: Boolean): Boolean {
    val rest = settled
    return isMoving && (isScrolled || position != rest?.position || isAtEnd != rest.isAtEnd)
}

/** Keeps the status bar readable over text that goes on behind it. */
@Composable
private fun StatusBarBackground(color: Color) {
    Spacer(Modifier.fillMaxWidth().windowInsetsTopHeight(WindowInsets.statusBars).background(color))
}

/** Keeps the status bar hidden while [isHidden] and the reader is open. */
@Composable
private fun StatusBar(isHidden: Boolean) {
    val controller = LocalActivity.current?.window?.insetsController ?: return
    LifecycleResumeEffect(controller, isHidden) {
        controller.systemBarsBehavior = WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        if (isHidden) controller.hide(Type.statusBars())
        onPauseOrDispose { controller.show(Type.statusBars()) }
    }
}
