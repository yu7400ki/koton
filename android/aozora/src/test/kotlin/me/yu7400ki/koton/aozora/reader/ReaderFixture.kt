package me.yu7400ki.koton.aozora.reader

import android.content.Context
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.junit4.ComposeTestRule
import java.nio.charset.Charset
import me.yu7400ki.koton.aozora.library.WorkInfo
import me.yu7400ki.koton.aozora.network.OpenedText
import me.yu7400ki.koton.aozora.network.WorkFiles
import me.yu7400ki.koton.aozora.network.zipOf
import me.yu7400ki.koton.aozora.text.CharacterTables
import me.yu7400ki.koton.aozora.text.readBook
import me.yu7400ki.koton.compose.ReaderMode

internal val WORK = WorkInfo("1", "題", "", "作者", "https://card", null, "")

/** The middle of the page makes the document for pages another one than that for a scroll. */
private val TEXT =
    "題\r\n作者\r\n\r\n［＃ページの左右中央］\r\n中央\r\n［＃改ページ］\r\n" +
        (1..200).joinToString("\r\n") { "　第${it}段落の文である。その次の文は、少し長く書いてあるので、何行かに渡る。" }

/** Opens [WORK], whose paragraphs each say their number. */
internal fun openWork(context: Context, isContinuous: Boolean): OpenedBook {
    val files = WorkFiles.read(zipOf("text.txt" to TEXT.toByteArray(Charset.forName("windows-31j"))).inputStream())
    val book = readBook(files.text, CharacterTables.load(context.assets), isContinuous = isContinuous)
    val mode = if (isContinuous) ReaderMode.HorizontalScroll else ReaderMode.VerticalPages
    return OpenedBook(WORK, book, mode, OpenedText(files, "2020-01-01", null), 1f)
}

/** Returns the numbers of the paragraphs whose starts are on the screen. */
internal fun ComposeTestRule.shownNumbers(): List<Int> {
    val nodes = onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.Text)).fetchSemanticsNodes()
    val texts = nodes.flatMap { it.config.getOrNull(SemanticsProperties.Text).orEmpty() }
    return texts.mapNotNull { text -> Regex("第(\\d+)段落").find(text.text)?.groupValues?.get(1)?.toInt() }
}
