package me.yu7400ki.koton.sample

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.compose.ReaderColors
import me.yu7400ki.koton.compose.ReaderDefaults

private enum class Screen(val label: String) {
    Novel("小説を読む"),
    Comic("漫画を読む"),
    Columns("表と段組を読む"),
    NovelExample("NovelScreen を開く"),
    ChapterExample("ChapterScreen を開く"),
    CanvasExample("PageView を開く")
}

/** A menu of the screens, and the screen that the user opened from it. */
@Composable
fun SampleApp() {
    var screen by rememberSaveable { mutableStateOf<Screen?>(null) }
    val record = rememberSaveable(saver = ReadingRecord.Saver) { ReadingRecord() }
    var style by rememberSaveable(stateSaver = StyleSaver) { mutableStateOf(StartStyle) }
    var comicPage by rememberSaveable { mutableIntStateOf(0) }
    val colors = ReaderDefaults.colors()
    BackHandler(enabled = screen != null) { screen = null }
    Box(Modifier.fillMaxSize().background(colors.background)) {
        when (screen) {
            null -> Menu(colors) { screen = it }
            Screen.Novel -> NovelReader(record, style, { style = it }, colors, onClose = { screen = null })
            Screen.Comic -> Comic(comicPage) { comicPage = it }
            Screen.Columns -> ColumnsReader(colors)
            Screen.NovelExample -> NovelExample()
            Screen.ChapterExample -> ChapterExample()
            Screen.CanvasExample -> CanvasExample()
        }
    }
}

@Composable
private fun Menu(colors: ReaderColors, onOpen: (Screen) -> Unit) {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).safeDrawingPadding().padding(16.dp)) {
        for (screen in Screen.entries) {
            LabelButton(screen.label, colors) { onOpen(screen) }
        }
    }
}
