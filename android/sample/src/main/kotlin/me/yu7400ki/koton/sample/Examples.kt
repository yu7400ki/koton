package me.yu7400ki.koton.sample

import android.graphics.Color as AndroidColor
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.painter.Painter
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.compose.ReaderDefaults
import samples.Chapter
import samples.ChapterScreen
import samples.MangaScreen
import samples.NovelScreen
import samples.PageView
import samples.layOutPages

/** Characters that the font of the examples has. */
private val text = "　朝の窓辺で、遠い灯台が静かに時を刻んでいた。\n".repeat(40)

@Composable
fun NovelExample() = NovelScreen(text)

@Composable
fun ChapterExample() {
    var number by rememberSaveable { mutableIntStateOf(1) }
    var fontSize by rememberSaveable { mutableIntStateOf(18) }
    var scrolls by rememberSaveable { mutableStateOf(false) }
    val chapter = remember(number) { Chapter("$number", Document.fromPlainText(text), TextPosition.Start) }
    val hits = remember(chapter) { chapter.document.search("灯台") }
    val colors = ReaderDefaults.colors()
    Column(Modifier.fillMaxSize().safeDrawingPadding()) {
        Row {
            LabelButton("文字を大きくする", colors) { fontSize += 2 }
            LabelButton(if (scrolls) "ページで表示" else "スクロールで表示", colors) { scrolls = !scrolls }
        }
        Box(Modifier.weight(1f)) {
            ChapterScreen(
                chapter = chapter,
                fontSize = fontSize.sp,
                scrolls = scrolls,
                bookmarks = listOf(TextPosition(20, 0)),
                hits = hits,
                onSave = {},
                onFinish = {},
                onNextChapter = { number += 1 }
            )
        }
    }
}

@Composable
fun CanvasExample() {
    val context = LocalContext.current
    val layout by produceState<DocumentLayout?>(null) {
        value = withContext(Dispatchers.IO) { layOutPages(context, text) }
    }
    layout?.let { pages ->
        AndroidView(
            factory = {
                PageView(it, pages).apply {
                    setBackgroundColor(AndroidColor.WHITE)
                    setOnClickListener { page = (page + 1) % pages.pageCount }
                }
            },
            modifier = Modifier.fillMaxSize().safeDrawingPadding()
        )
    }
}

/** Shows pages of drawn frames. The next episode starts at its first page. */
@Composable
fun Comic(savedPage: Int, onSave: (Int) -> Unit) {
    var episode by rememberSaveable { mutableIntStateOf(1) }
    val pages = remember(episode) { List(12) { FramesPainter(episode * 31 + it) } }
    MangaScreen(
        episodeId = "$episode",
        pages = pages,
        savedPage = savedPage,
        onSave = onSave,
        onToggleControls = {},
        onNextEpisode = {
            onSave(0)
            episode += 1
        }
    )
}

/** Draws a page of three rows of frames, whose sizes and shades depend on [seed]. */
private class FramesPainter(private val seed: Int) : Painter() {
    override val intrinsicSize = Size(1_000f, 1_500f)

    override fun DrawScope.onDraw() {
        drawRect(Color.White)
        val margin = size.width / 25
        val height = (size.height - margin * 4) / 3
        for (row in 0..2) {
            val split = 0.3f + (seed * 7 + row * 3) % 5 * 0.1f
            val width = size.width - margin * 3
            val top = margin + row * (height + margin)
            frame(Offset(margin, top), Size(width * split, height), shade = (seed + row) % 4)
            frame(Offset(margin * 2 + width * split, top), Size(width * (1 - split), height), (seed + row + 2) % 4)
        }
    }

    private fun DrawScope.frame(topLeft: Offset, size: Size, shade: Int) {
        drawRect(Color.Black.copy(alpha = 0.1f + shade * 0.15f), topLeft, size)
        drawRect(Color.Black, topLeft, size, style = Stroke(this.size.width / 200))
    }
}
