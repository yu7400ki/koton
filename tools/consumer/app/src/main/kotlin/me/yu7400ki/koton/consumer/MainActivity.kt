package me.yu7400ki.koton.consumer

import android.content.Context
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.KotonException
import me.yu7400ki.koton.LayoutFrame
import me.yu7400ki.koton.LayoutOptions
import me.yu7400ki.koton.LoadedFont
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.WritingMode
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.compose.DocumentReader
import me.yu7400ki.koton.compose.DocumentSample
import me.yu7400ki.koton.compose.rememberDocumentReaderState
import me.yu7400ki.koton.pager.ReaderPager
import me.yu7400ki.koton.pager.rememberReaderPagerState

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { Readers() }
    }
}

private val document = buildDocument {
    paragraph {
        text("山の")
        ruby("東京", "とうきょう")
        text("で")
        emphasis("使う")
        text("。")
    }
    image("map", 300f, 200f, "地図")
    paragraph("次の行。")
}

/** Shows a reader, a sample, pages without a layout, and a report of calls without Compose. */
@Composable
private fun Readers() {
    val context = LocalContext.current
    val font = remember { FontSource.asset(context, "complete.ttf") }
    val state = rememberDocumentReaderState("document")
    val report by produceState("") { value = withContext(Dispatchers.Default) { callsWithoutCompose(context, font) } }
    Column(Modifier.fillMaxSize().background(Color.White).safeDrawingPadding()) {
        BasicText("$report status=${state.status}")
        DocumentReader(
            document = document,
            font = font,
            modifier = Modifier.weight(1f),
            state = state,
            drawBehindText = { text ->
                for (rect in text.rects(PositionRange(TextPosition.Start, TextPosition(0, 2)))) {
                    drawRect(Color.Yellow, rect.topLeft, rect.size)
                }
            },
            end = { BasicText("the end") }
        )
        DocumentSample(document, font, Modifier.fillMaxWidth().height(160.dp))
        ReaderPager(
            state = rememberReaderPagerState("pages") { 3 },
            modifier = Modifier.fillMaxWidth().height(160.dp),
            overlay = { page -> BasicText("overlay $page", Modifier.align(Alignment.BottomCenter)) }
        ) { page ->
            Box(Modifier.fillMaxSize()) { BasicText("page $page") }
        }
    }
}

private fun callsWithoutCompose(context: Context, source: FontSource): String {
    val font = LoadedFont.load(source)
    val frame = LayoutFrame.grid(WritingMode.VerticalRl, characters = 12, lines = 5)
    val layout = font.layOut(document, LayoutOptions(fontSize = 48f), frame)
    val hit = layout.hitTest(0, layout.pageWidth - 60f, 100f)
    val missing =
        try {
            LoadedFont.load(FontSource.asset(context, "none"))
            null
        } catch (e: KotonException) {
            e.reason
        }
    return "lines=${layout.lines.size} hit=${hit?.position?.block} reason=$missing"
}
