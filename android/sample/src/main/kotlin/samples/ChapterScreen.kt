package samples

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.TextUnit
import kotlinx.coroutines.flow.filterNotNull
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.compose.DocumentReader
import me.yu7400ki.koton.compose.ReaderMode
import me.yu7400ki.koton.compose.ReaderStyle
import me.yu7400ki.koton.compose.rememberDocumentReaderState
import me.yu7400ki.koton.pager.MoveCause

class Chapter(val id: String, val document: Document, val saved: TextPosition)

@Composable
fun ChapterScreen(
    chapter: Chapter,
    fontSize: TextUnit,
    scrolls: Boolean,
    bookmarks: List<TextPosition>,
    hits: List<PositionRange>,
    onSave: (TextPosition) -> Unit,
    onFinish: () -> Unit,
    onNextChapter: () -> Unit,
) {
    // Another chapter starts at its own saved position.
    val state = rememberDocumentReaderState(key = chapter.id, initialPosition = chapter.saved)
    LaunchedEffect(state) {
        snapshotFlow { state.settled }.filterNotNull().collect { stop ->
            if (stop.cause == MoveCause.User || stop.cause == MoveCause.Jump) onSave(stop.position)
            if (stop.cause == MoveCause.User && stop.isForward && stop.isTextEndShown) onFinish()
        }
    }
    Column {
        for (bookmark in bookmarks) {
            val paragraph = chapter.document.blockAt(bookmark) as? Block.Paragraph
            BasicText(paragraph?.text?.take(20) ?: "しおり", Modifier.clickable { state.requestScrollTo(bookmark) })
        }
        DocumentReader(
            document = chapter.document,
            font = FontSource.asset(LocalContext.current, "NotoSerifJP-Regular.otf"),
            modifier = Modifier.weight(1f),
            state = state,
            style =
                ReaderStyle(
                    mode = if (scrolls) ReaderMode.HorizontalScroll else ReaderMode.VerticalPages,
                    fontSize = fontSize,
                ),
            drawBehindText = { text ->
                for (hit in hits) {
                    for (rect in text.rects(hit)) drawRect(Color.Yellow, rect.topLeft, rect.size)
                }
            },
            end = { BasicText("次の話", Modifier.clickable(onClick = onNextChapter)) },
        )
    }
}
