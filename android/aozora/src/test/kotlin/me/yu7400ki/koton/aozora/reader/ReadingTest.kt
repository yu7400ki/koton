package me.yu7400ki.koton.aozora.reader

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import java.nio.charset.Charset
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.aozora.library.Bookmark
import me.yu7400ki.koton.aozora.library.Library
import me.yu7400ki.koton.aozora.library.LibraryDatabase
import me.yu7400ki.koton.aozora.library.Place
import me.yu7400ki.koton.aozora.library.WorkInfo
import me.yu7400ki.koton.aozora.network.OpenedText
import me.yu7400ki.koton.aozora.network.WorkFiles
import me.yu7400ki.koton.aozora.network.zipOf
import me.yu7400ki.koton.aozora.text.CharacterTables
import me.yu7400ki.koton.aozora.text.bookFonts
import me.yu7400ki.koton.aozora.text.readBook
import me.yu7400ki.koton.compose.DocumentReader
import me.yu7400ki.koton.compose.DocumentReaderState
import me.yu7400ki.koton.compose.ReaderMode
import me.yu7400ki.koton.compose.ReaderStyle
import me.yu7400ki.koton.pager.MoveCause
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

private val WORK = WorkInfo("1", "題", "", "作者", "https://card", null, "")

/** The middle of the page makes the document for pages another one than that for a scroll. */
private val TEXT =
    "題\r\n作者\r\n\r\n［＃ページの左右中央］\r\n中央\r\n［＃改ページ］\r\n" +
        (1..200).joinToString("\r\n") { "　第${it}段落の文である。その次の文は、少し長く書いてあるので、何行かに渡る。" }

@RunWith(RobolectricTestRunner::class)
class ReadingTest {
    @get:Rule
    val compose = createComposeRule()

    private val context = RuntimeEnvironment.getApplication()
    private val scope = CoroutineScope(Job() + Dispatchers.Unconfined)
    private val database = LibraryDatabase(context)
    private val library = runBlocking { Library.read(database, scope, Dispatchers.Unconfined) }
    private val pages = book(isContinuous = false)
    private val scroll = book(isContinuous = true)
    private val state = DocumentReaderState("1", TextPosition(100, 0))
    private val reading = Reading(state, library, pages)
    private val causes = mutableListOf<MoveCause>()
    private lateinit var readerScope: CoroutineScope
    private var shown by mutableStateOf(pages)

    private val read = pages.text.placeAt(state.position)
    private lateinit var bookmark: Bookmark
    private val saved: Place? get() = library.records[WORK.id]?.place

    private fun book(isContinuous: Boolean): OpenedBook {
        val files = WorkFiles.read(zipOf("text.txt" to TEXT.toByteArray(Charset.forName("windows-31j"))).inputStream())
        val book = readBook(files.text, CharacterTables.load(context.assets), 1f, isContinuous)
        return OpenedBook(WORK, book, isContinuous, OpenedText(files, "2020-01-01", null), 1f)
    }

    @Before
    fun openAtThePlace() {
        library.open(WORK)
        library.saveProgress(WORK.id, read, pages.text.length)
        bookmark = library.addBookmark(WORK.id, pages.text.placeAt(TextPosition(20, 5)), "")
    }

    @After
    fun close() {
        scope.cancel()
        database.close()
    }

    /** Shows the text, and takes over its stops as the screen of the reader does. */
    private fun showReader() {
        compose.setContent {
            readerScope = rememberCoroutineScope()
            LaunchedEffect(Unit) {
                snapshotFlow { state.settled }.filterNotNull().collect {
                    causes += it.cause
                    reading.takeStop()
                }
            }
            DocumentReader(
                shown.book.document,
                bookFonts(context),
                Modifier.fillMaxSize(),
                state,
                style = ReaderStyle(if (shown.isContinuous) ReaderMode.HorizontalScroll else ReaderMode.VerticalPages),
                drawBehindText = { drawMarks(it, reading, Color.Red) }
            )
        }
        waitForTheText()
    }

    private fun waitForTheText() {
        compose.waitUntil(10_000) {
            compose.waitForIdle()
            state.layout?.frame?.isContinuous == shown.isContinuous && state.settled != null
        }
        compose.waitForIdle()
    }

    private fun run(action: () -> Unit) {
        compose.runOnIdle(action)
        compose.waitForIdle()
    }

    private fun moveForward() {
        run { readerScope.launch { state.moveForward() } }
        assertEquals(MoveCause.User, causes.last())
    }

    @Test
    fun aBookmarkThatIsOpenedBeforeTheTextIsShownLeavesThePlace() {
        reading.show(bookmark)
        assertNull(state.settled)
        showReader()
        assertEquals(MoveCause.Jump, causes.first())
        assertEquals(bookmark.place.position, state.position)
        assertEquals(read, saved)

        moveForward()
        assertTrue(saved!!.position > bookmark.place.position)
        assertTrue(saved!!.position < read.position)
    }

    @Test
    fun aBookmarkThatIsOpenedWithAnotherDocumentLeavesThePlace() {
        showReader()
        causes.clear()
        run {
            reading.show(bookmark)
            reading.takeStop()
            shown = scroll
        }
        waitForTheText()
        assertEquals(listOf(MoveCause.Jump, MoveCause.Jump), causes)
        assertEquals(read, saved)
    }

    @Test
    fun aNewLayoutAtABookmarkLeavesThePlace() {
        showReader()
        for (next in listOf(scroll, pages)) {
            run { reading.show(bookmark) }
            run { shown = next }
            waitForTheText()
            assertEquals(MoveCause.Relayout, causes.last())
            assertEquals(read, saved)
        }
    }

    @Test
    fun aFoundPlaceLeavesThePlaceUntilTheUserGoesOn() {
        showReader()
        val found = listOf(150, 160).map { PositionRange(TextPosition(it, 0), TextPosition(it, 2)) }
        for (place in found) {
            run { reading.show(place, found) }
            assertEquals(place.start, state.position)
            assertEquals(read, saved)
            assertEquals(found, reading.found)
        }

        moveForward()
        assertEquals(state.position, saved?.position)
        assertTrue(reading.found.isEmpty())
    }

    @Test
    fun aMoveFromABookmarkToAnotherPlaceIsSaved() {
        showReader()
        val target = TextPosition(60, 0)
        for (move in listOf({ reading.goTo(target) }, { reading.goToStop(state.layout!!.pageOf(target)!!) })) {
            run { reading.show(bookmark) }
            run { move() }
            assertEquals(state.position, saved?.position)
            assertTrue(saved!!.position > bookmark.place.position)
            library.saveProgress(WORK.id, read, pages.text.length)
        }
    }

    @Test
    fun aRibbonIsBesideTheLineOfABookmarkInScrolledText() {
        shown = scroll
        showReader()
        run { reading.show(bookmark) }
        val ribbon = redPixels()
        val position = bookmark.place.position
        val line = state.rects(PositionRange(position, TextPosition(position.block, position.offset + 1))).single()
        assertEquals(line.top, ribbon.minOf { it.y }.toFloat(), 2f)
        val gap = with(compose.density) { 2.dp.toPx() }
        assertEquals(state.layoutOrigin!!.x - gap, ribbon.maxOf { it.x } + 1f, 1f)

        run { shown = pages }
        waitForTheText()
        assertEquals(emptyList<IntOffset>(), redPixels())
    }

    private fun redPixels(): List<IntOffset> {
        val pixels = compose.onRoot().captureToImage().toPixelMap()
        return (0 until pixels.height).flatMap { y -> (0 until pixels.width).map { x -> IntOffset(x, y) } }
            .filter { pixels[it.x, it.y] == Color.Red }
    }

    @Test
    fun theLastMoveBeforeABookmarkIsSaved() {
        showReader()
        val target = TextPosition(60, 0)
        run {
            reading.goTo(target)
            reading.show(bookmark)
        }
        assertEquals(target, saved?.position)
    }

    @Test
    fun theEndOfTheTextAfterABookmarkFinishesTheWork() {
        showReader()
        val last = library.addBookmark(WORK.id, pages.text.placeAt(TextPosition(185, 0)), "")
        run { reading.show(last) }
        assertEquals(read, saved)
        while (!state.settled!!.isTextEndShown) moveForward()
        assertEquals(true, library.records[WORK.id]?.isFinished)
    }
}
