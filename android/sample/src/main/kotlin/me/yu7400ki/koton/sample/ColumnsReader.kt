package me.yu7400ki.koton.sample

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Density
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.compose.DocumentReader
import me.yu7400ki.koton.compose.DocumentTable
import me.yu7400ki.koton.compose.PageFrame
import me.yu7400ki.koton.compose.ReaderColors
import me.yu7400ki.koton.compose.ReaderFramePolicy
import me.yu7400ki.koton.compose.ReaderMode
import me.yu7400ki.koton.compose.ReaderSpace
import me.yu7400ki.koton.compose.ReaderStyle
import me.yu7400ki.koton.compose.rememberReaderSelection

/** The space between two columns in characters. */
private const val GAP = 2

/** Divides the pages of the default policy into [count] columns. */
private data class Columns(val count: Int) : ReaderFramePolicy by ReaderFramePolicy.Default {
    override fun Density.pageFrame(space: ReaderSpace): PageFrame {
        val page = with(ReaderFramePolicy.Default) { pageFrame(space) }
        val characters = ((page.characters - (count - 1) * GAP) / count).coerceAtLeast(1)
        return PageFrame(characters, page.lines, page.left, page.top, count, GAP.toFloat())
    }
}

/** Shows text with tables in one column or in two. A tap on a table opens it in a window, in which it scrolls. */
@Composable
fun ColumnsReader(colors: ReaderColors) {
    val document = remember { documentWithTable() }
    val font = FontSource.system("serif")
    var mode by rememberSaveable { mutableStateOf(ReaderMode.VerticalPages) }
    var columns by rememberSaveable { mutableIntStateOf(2) }
    var table by remember { mutableStateOf<TextPosition?>(null) }
    Column(Modifier.fillMaxSize().safeDrawingPadding()) {
        Row {
            val next = ReaderMode.entries[(mode.ordinal + 1) % ReaderMode.entries.size]
            LabelButton(modes.getValue(next) + "で表示", colors) { mode = next }
            if (mode != ReaderMode.HorizontalScroll) {
                LabelButton("${3 - columns} 段で表示", colors) { columns = 3 - columns }
            }
        }
        DocumentReader(
            document = document,
            font = font,
            modifier = Modifier.weight(1f),
            selection = rememberReaderSelection(),
            style = ReaderStyle(mode = mode),
            colors = colors,
            framePolicy = Columns(columns),
            contentInsets = WindowInsets(0),
            onTableTap = { table = it }
        )
    }
    table?.let { position ->
        Dialog(onDismissRequest = { table = null }, DialogProperties(usePlatformDefaultWidth = false)) {
            Column(Modifier.fillMaxSize().background(colors.background)) {
                LabelButton("表を閉じる", colors) { table = null }
                DocumentTable(
                    document = document,
                    position = position,
                    font = font,
                    modifier = Modifier.weight(1f),
                    selection = rememberReaderSelection(),
                    colors = colors
                )
            }
        }
    }
}
