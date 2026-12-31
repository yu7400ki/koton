package samples

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.TextUnit
import kotlinx.coroutines.flow.filterNotNull
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.ParagraphFormat
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.compose.DocumentReader
import me.yu7400ki.koton.compose.ReaderStyle
import me.yu7400ki.koton.compose.rememberDocumentReaderState

val firstChapter = buildDocument {
    heading(1, "第一章", ParagraphFormat(scale = 1.4f, linesAfter = 1))
    val note = note("夏目漱石「吾輩は猫である」の書き出し。")
    paragraph {
        text("　")
        ruby("吾輩", "わがはい")
        text("は猫である。")
        noteMark("＊", note)
        text("名前はまだ無い。")
    }
}

@Composable
fun FirstChapterScreen(saved: TextPosition, onSave: (TextPosition) -> Unit, fontSize: TextUnit) {
    val state = rememberDocumentReaderState(key = "first", initialPosition = saved)
    LaunchedEffect(state) {
        snapshotFlow { state.settled }.filterNotNull().collect { onSave(it.position) }
    }
    DocumentReader(
        document = firstChapter,
        font = FontSource.asset(LocalContext.current, "NotoSerifJP-Regular.otf"),
        state = state,
        style = ReaderStyle(fontSize = fontSize),
    )
}
