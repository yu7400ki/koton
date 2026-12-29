package me.yu7400ki.koton.compose

import android.graphics.fonts.Font
import android.graphics.fonts.FontVariationAxis
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.text
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeLeft
import androidx.compose.ui.test.swipeRight
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import java.io.FileNotFoundException
import java.nio.ByteBuffer
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.KotonException
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.pager.MoveCause
import me.yu7400ki.koton.pager.PageDirection
import me.yu7400ki.koton.pager.ReaderPager
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** A font of the tests, which consists of boxes. */
data class TestFont(val name: String = "complete.ttf") : FontSource() {
    var openCount = 0
        private set

    override fun open(): Font {
        openCount += 1
        val stream = TestFont::class.java.getResourceAsStream("/$name") ?: throw FileNotFoundException(name)
        val data = stream.use { it.readBytes() }
        val buffer = ByteBuffer.allocateDirect(data.size).put(data).apply { flip() }
        return Font.Builder(buffer).setFontVariationSettings(emptyArray<FontVariationAxis>()).build()
    }
}

/** More layouts than a test has a reason for. */
private const val MAX_LAYOUTS = 100

/** Shows a text on pages, and records its stops and layouts. */
@RunWith(RobolectricTestRunner::class)
abstract class ReaderTest {
    @get:Rule
    val composeRule: ComposeContentTestRule = createComposeRule()

    /** Lays text out at once, or waits for [finish] while [waits]. */
    internal inner class TestTypesetter : Typesetter {
        private val layouts = Layouts(Dispatchers.Unconfined)

        val requests = mutableListOf<Conditions>()
        var waits = false
        private var running: CompletableDeferred<KotonException?>? = null

        /** The failure of every layout, or null when they succeed. */
        var failure: KotonException? = null

        override suspend fun layOut(conditions: Conditions): DocumentLayout {
            requests += conditions
            check(requests.size <= MAX_LAYOUTS) { "The reader lays its text out again and again" }
            val failure = if (waits) CompletableDeferred<KotonException?>().also { running = it }.await() else failure
            if (failure != null) throw failure
            return layouts.layOut(conditions)
        }

        /** Ends the running layout, with [failure] unless it is null. */
        fun finish(failure: KotonException? = null) {
            composeRule.runOnIdle {
                val layout = checkNotNull(running) { "No layout is running" }
                running = null
                layout.complete(failure)
            }
            composeRule.waitForIdle()
        }

        val isRunning: Boolean get() = running != null
    }

    internal val typesetter = TestTypesetter()

    /** Paragraphs of 100 characters, which need three vertical lines each in the default style. */
    protected fun document(name: String = "あ", paragraphs: Int = 30): Document =
        Document.fromPlainText(List(paragraphs) { name.repeat(100) }.joinToString("\n"))

    protected var document by mutableStateOf(document())
    protected var font: FontSource by mutableStateOf(TestFont())
    protected var style by mutableStateOf(ReaderStyle())
    protected var framePolicy: ReaderFramePolicy by mutableStateOf(ReaderFramePolicy.Default)
    protected var contentInsets by mutableStateOf(WindowInsets(0, 0, 0, 0))
    protected var size by mutableStateOf(DpSize(400.dp, 800.dp))
    protected var density by mutableStateOf(Density(1f))
    protected var hasEnd by mutableStateOf(true)
    protected var isSubstituted by mutableStateOf(false)

    /** The documents and positions of the pages that were drawn, in order. */
    protected val drawn = mutableListOf<Pair<Document, Int>>()

    protected val stops = mutableListOf<ReaderStop>()

    /** The scope of the reader, for its suspending functions. */
    protected lateinit var scope: CoroutineScope

    protected fun newState(position: TextPosition = TextPosition.Start, isAtEnd: Boolean = false) =
        DocumentReaderState("text", position, isAtEnd)

    @Composable
    protected fun Reader(state: DocumentReaderState) {
        scope = rememberCoroutineScope()
        LaunchedEffect(state) { snapshotFlow { state.settled }.collect { stop -> stop?.let { stops += it } } }
        CompositionLocalProvider(LocalDensity provides density) { Text(state) }
    }

    @Composable
    private fun Text(state: DocumentReaderState) {
        LaidOutText(
            document = document,
            font = font,
            state = state,
            style = style,
            framePolicy = framePolicy,
            contentInsets = contentInsets,
            modifier = Modifier.requiredSize(size),
            isSubstituted = isSubstituted,
            typesetter = typesetter
        ) {
            val pages = state.pagesOf(document) ?: return@LaidOutText
            ReaderPager(
                state = pages.pager,
                direction = PageDirection.LeftToRight,
                end = if (hasEnd) ({ TestPage("end") }) else null
            ) { page ->
                state.layout?.let { drawn += it.document to page }
                TestPage("page $page")
            }
        }
    }

    @Composable
    private fun TestPage(name: String) {
        Box(Modifier.fillMaxSize().testTag(name).semantics { text = AnnotatedString(name) })
    }

    protected fun show(state: DocumentReaderState = newState()): DocumentReaderState {
        composeRule.setContent { Reader(state) }
        composeRule.waitForIdle()
        return state
    }

    /** Shows [state], and forgets its first stop and layout. */
    protected fun showReady(state: DocumentReaderState = newState()): DocumentReaderState {
        show(state)
        assertEquals(ReaderStatus.Ready, state.status)
        stops.clear()
        typesetter.requests.clear()
        drawn.clear()
        return state
    }

    protected fun change(block: () -> Unit) {
        composeRule.runOnIdle(block)
        composeRule.waitForIdle()
    }

    protected fun swipeForward() {
        composeRule.onRoot().performTouchInput { swipeLeft() }
        composeRule.waitForIdle()
    }

    protected fun swipeBack() {
        composeRule.onRoot().performTouchInput { swipeRight() }
        composeRule.waitForIdle()
    }

    /** Runs [block] while the test moves the clock, and then lets every motion end. */
    protected fun withPausedClock(block: () -> Unit) {
        composeRule.mainClock.autoAdvance = false
        block()
        composeRule.mainClock.advanceTimeBy(3_000)
        composeRule.mainClock.autoAdvance = true
        composeRule.waitForIdle()
    }

    protected fun DocumentReaderState.pageOfPosition(): Int = checkNotNull(checkNotNull(layout).pageOf(position))

    protected fun DocumentReaderState.startOf(page: Int): TextPosition =
        checkNotNull(checkNotNull(layout).run { rangeOf(linesOf(page)) }).start

    protected val DocumentReaderState.lastPage: Int get() = checkNotNull(layout).pageCount - 1

    protected fun assertStop(
        position: TextPosition,
        cause: MoveCause,
        isForward: Boolean = false,
        isAtEnd: Boolean = false,
        stop: ReaderStop? = stops.lastOrNull()
    ) {
        assertNotNull(stop)
        assertEquals(position, stop!!.position)
        assertEquals(cause, stop.cause)
        assertEquals(isForward, stop.isForward)
        assertEquals(isAtEnd, stop.isAtEnd)
    }
}
