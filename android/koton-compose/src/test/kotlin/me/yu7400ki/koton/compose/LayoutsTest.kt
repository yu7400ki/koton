package me.yu7400ki.koton.compose

import java.util.concurrent.Executors
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.runBlocking
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.FontSpec
import me.yu7400ki.koton.KotonException
import me.yu7400ki.koton.LayoutFrame
import me.yu7400ki.koton.LayoutOptions
import me.yu7400ki.koton.LoadedFont
import me.yu7400ki.koton.WritingMode
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class LayoutsTest {
    private val dispatcher = Executors.newSingleThreadExecutor().asCoroutineDispatcher()
    private val loaded = mutableListOf<FontSpec>()
    private val layouts =
        Layouts(dispatcher) {
            loaded += it
            LoadedFont.load(it)
        }

    @After
    fun close() = dispatcher.close()

    private fun conditions(name: String, fontSize: Float = 20f) = Conditions(
        Document.fromPlainText("あいう"),
        TestFont(name),
        ReaderMode.VerticalPages,
        LayoutOptions(fontSize, fontSize * 1.7f),
        lineHeightRatio = 1.7f,
        frame = LayoutFrame.grid(WritingMode.VerticalRl, 10, 5)
    )

    @Test
    fun aFontIsLoadedOnceForItsLayouts() = runBlocking {
        val sizes = listOf(20f, 14f, 28f)
        val results = sizes.map { async { layouts.layOut(conditions("complete.ttf", it)) } }.awaitAll()
        assertEquals(sizes, results.map { it.options.fontSize })
        assertEquals(1, loaded.size)
        layouts.layOut(conditions("no-line.ttf"))
        assertEquals(listOf(TestFont("complete.ttf"), TestFont("no-line.ttf")), loaded)
        assertEquals(3, results.size)
    }

    @Test
    fun aFontSizeInAnotherUnitThanSpHasItsOwnMessage() {
        val failure =
            assertThrows(KotonException::class.java) {
                runBlocking { layouts.layOut(conditions("complete.ttf", 0f).copy(isFontSizeInSp = false)) }
            }
        assertEquals(KotonException.Reason.InvalidOption, failure.reason)
        assertEquals("fontSize is in em or unspecified. It has to be in sp, as 20.sp is.", failure.message)
    }

    @Test
    fun aFontThatFailedIsLoadedAgain() {
        repeat(2) {
            val failure =
                assertThrows(KotonException::class.java) {
                    runBlocking { layouts.layOut(conditions("absent.ttf")) }
                }
            assertEquals(KotonException.Reason.FontNotFound, failure.reason)
        }
        assertEquals(2, loaded.size)
    }
}
