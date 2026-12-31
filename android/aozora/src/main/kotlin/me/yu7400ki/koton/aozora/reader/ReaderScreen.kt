package me.yu7400ki.koton.aozora.reader

import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityManager.TouchExplorationStateChangeListener
import android.widget.Toast
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.aozora.library.Library
import me.yu7400ki.koton.aozora.library.ReaderSettings
import me.yu7400ki.koton.aozora.library.WorkInfo
import me.yu7400ki.koton.aozora.network.FetchException
import me.yu7400ki.koton.aozora.network.Problem
import me.yu7400ki.koton.compose.ReaderDefaults
import me.yu7400ki.koton.compose.ReaderMode

/** What the reader has after it asked for a work. */
private sealed interface Loaded {
    /** The [book] for [mode], which starts at [start]. */
    class Text(val book: OpenedBook, val mode: ReaderMode, val start: TextPosition) : Loaded

    class Failure(val problem: Problem) : Loaded
}

/**
 * Opens the work with [workId], which the library has, at the place where the user left it.
 *
 * @param library the library, or null while it is read.
 * @param bookmarkId the bookmark to start at in place of the last place, or null.
 * @param next the work that follows, or null when there is none.
 */
@Composable
fun ReaderScreen(
    workId: String,
    bookmarkId: Long?,
    library: Library?,
    books: Books,
    settings: ReaderSettings,
    onChange: (ReaderSettings) -> Unit,
    next: WorkInfo?,
    onReadNext: () -> Unit,
    onBack: () -> Unit
) {
    val work = library?.records?.get(workId)?.work
    val density = LocalDensity.current.density
    var attempt by remember { mutableIntStateOf(0) }
    // The document and its mode change together, so that the text for pages is not shown as scrolled text.
    val loaded by produceState<Loaded?>(null, work?.id, settings.mode, attempt) {
        if (work == null) return@produceState
        if (value is Loaded.Failure) value = null
        value =
            try {
                val book = books.open(work, settings.mode == ReaderMode.HorizontalScroll, density)
                library.moveTo(workId, book.text)
                val bookmark = library.bookmarksOf(workId).find { it.id == bookmarkId }
                val place = bookmark?.place ?: library.records[workId]?.place
                Loaded.Text(book, settings.mode, place?.position ?: TextPosition.Start)
            } catch (e: FetchException) {
                Loaded.Failure(e.problem)
            }
    }
    // The bar with the way back comes while the text is read, and stays until its layout is ready.
    val isSlow by produceState(false, work?.id, settings.mode, attempt) {
        value = false
        delay(SLOW_LOAD_MILLIS)
        value = true
    }
    val hasScreenReader = hasScreenReader()
    ReaderTheme(settings.pageColor) {
        val colors = settings.pageColor.readerColors
        Box(Modifier.fillMaxSize().background(colors.background)) {
            when (val result = loaded) {
                is Loaded.Text ->
                    BookReader(
                        result.book,
                        result.start,
                        checkNotNull(library),
                        result.mode,
                        settings,
                        onChange,
                        hasScreenReader,
                        isSlow,
                        next,
                        onReadNext,
                        onBack
                    )

                else -> {
                    val problem = (result as? Loaded.Failure)?.problem
                    if (problem == null) ReaderDefaults.Loading(colors) else FetchFailure(problem) { attempt++ }
                    ReaderTopBar(isSlow || problem != null || hasScreenReader, work, null, {}, onBack, {})
                }
            }
        }
    }
    (loaded as? Loaded.Text)?.book?.let { SaveFailure(it) }
}

/** Says why there is no text. The bar with the way back is above it. */
@Composable
private fun FetchFailure(problem: Problem, onRetry: () -> Unit) {
    Column(
        Modifier.fillMaxSize().safeDrawingPadding().verticalScroll(rememberScrollState()).padding(24.dp, 88.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Text(
            if (problem == Problem.Offline) "オフラインです" else "本文を取得できませんでした",
            Modifier.semantics { liveRegion = LiveRegionMode.Polite }
        )
        Button(onClick = onRetry) { Text("本文を再読み込み") }
    }
}

/** Says once that the text of [book] is shown and not saved. */
@Composable
private fun SaveFailure(book: OpenedBook) {
    val context = LocalContext.current
    val message =
        when (book.problem) {
            null -> return
            Problem.OutOfSpace -> "空き容量が足りないため、本文を保存できませんでした"
            else -> "本文を保存できませんでした"
        }
    LaunchedEffect(book.work.id) { Toast.makeText(context, message, Toast.LENGTH_LONG).show() }
}

/** Whether a screen reader is on, whose users cannot tap the middle of the page to show the controls. */
@Composable
private fun hasScreenReader(): Boolean {
    val context = LocalContext.current
    val manager = remember(context) { context.getSystemService(AccessibilityManager::class.java) }
    var isOn by remember(manager) { mutableStateOf(manager.isTouchExplorationEnabled) }
    DisposableEffect(manager) {
        val listener = TouchExplorationStateChangeListener { isOn = it }
        manager.addTouchExplorationStateChangeListener(listener)
        onDispose { manager.removeTouchExplorationStateChangeListener(listener) }
    }
    return isOn
}

/** The time after which a work is one that the user waits for. */
private const val SLOW_LOAD_MILLIS = 1_000L
