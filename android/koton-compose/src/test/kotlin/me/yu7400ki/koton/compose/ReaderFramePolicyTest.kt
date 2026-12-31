package me.yu7400ki.koton.compose

import android.app.Activity
import android.graphics.Insets
import android.graphics.Rect
import android.os.Looper
import android.view.Gravity
import android.view.View
import android.widget.FrameLayout
import android.widget.FrameLayout.LayoutParams
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import me.yu7400ki.koton.WritingMode
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.util.ReflectionHelpers

/** Tests the default frames. The lengths of the screens are in dp, and a dp is 3 pixels. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class ReaderFramePolicyTest {
    private class Screen(
        val width: Float,
        val height: Float,
        val left: Float = 0f,
        val top: Float = 0f,
        val right: Float = 0f,
        val bottom: Float = 0f
    )

    private val phone = Screen(width = 412f, height = 892f, top = 40f, bottom = 24f)
    private val phoneOnItsSide = Screen(width = 892f, height = 412f, left = 47f, bottom = 24f)
    private val tablet = Screen(width = 800f, height = 1280f, top = 24f, bottom = 24f)
    private val tiny = Screen(width = 10f, height = 10f)
    private val screens = listOf(phone, phoneOnItsSide, tablet)
    private val sizes = listOf(14f, 18f, 20f, 24f, 32f)
    private val density = Density(3f)

    private fun Screen.space(mode: WritingMode, fontSize: Float) = ReaderSpace(
        mode,
        width * 3,
        height * 3,
        left * 3,
        top * 3,
        right * 3,
        bottom * 3,
        fontSize = fontSize * 3,
        lineHeight = fontSize * 3 * 1.7f
    )

    private fun Screen.vertical(fontSize: Float) = page(WritingMode.VerticalRl, fontSize)

    private fun Screen.horizontal(fontSize: Float) = page(WritingMode.HorizontalTb, fontSize)

    private fun Screen.page(mode: WritingMode, fontSize: Float): PageFrame =
        with(ReaderFramePolicy.Default) { density.pageFrame(space(mode, fontSize)) }

    private fun Screen.scroll(fontSize: Float): ScrollFrame =
        with(ReaderFramePolicy.Default) { density.scrollFrame(space(WritingMode.HorizontalTb, fontSize)) }

    private fun assertFrame(characters: Int, lines: Int, left: Float, top: Float, frame: PageFrame) {
        assertEquals("characters", characters, frame.characters)
        assertEquals("lines", lines, frame.lines)
        assertEquals("left", left * 3, frame.left, 0.01f)
        assertEquals("top", top * 3, frame.top, 0.01f)
    }

    @Test
    fun verticalPagesFillTheScreensInsideOfTheirMargins() {
        assertFrame(characters = 38, lines = 11, left = 26f, top = 72f, phone.vertical(20f))
        assertFrame(characters = 16, lines = 23, left = 62f, top = 32f, phoneOnItsSide.vertical(20f))
        assertFrame(characters = 45, lines = 22, left = 33f, top = 56f, tablet.vertical(20f))
    }

    @Test
    fun horizontalPagesFillTheScreensInsideOfTheirMargins() {
        assertFrame(characters = 18, lines = 22, left = 26f, top = 92f, phone.horizontal(20f))
        assertFrame(characters = 38, lines = 9, left = 66f, top = 52f, phoneOnItsSide.horizontal(20f))
        assertFrame(characters = 37, lines = 34, left = 30f, top = 76f, tablet.horizontal(20f))
        assertEquals(40, tablet.horizontal(14f).characters)
    }

    @Test
    fun scrolledTextHasLinesOfAtMostTheReadableLength() {
        assertEquals(18, phone.scroll(20f).characters)
        assertEquals(30, phoneOnItsSide.scroll(20f).characters)
        assertEquals(40, tablet.scroll(14f).characters)
        assertEquals(92f * 3, phone.scroll(20f).top, 0.01f)
    }

    @Test
    fun keepsOneLineOfOneCharacterOnTheSmallestScreen() {
        for (frame in listOf(tiny.vertical(20f), tiny.horizontal(20f))) {
            assertEquals(1, frame.characters)
            assertEquals(1, frame.lines)
        }
        assertEquals(1, tiny.scroll(20f).characters)
    }

    @Test
    fun leavesTheSameMarginOnBothSidesOfTheLines() {
        for (screen in screens) {
            for (size in sizes) {
                val page = screen.vertical(size)
                val lines = size * 3 + (page.lines - 1) * size * 3 * 1.7f
                assertEquals(page.left, screen.width * 3 - page.left - lines, 0.01f)
                assertTrue(page.left >= (maxOf(screen.left, screen.right) + 12) * 3)
            }
        }
    }

    @Test
    fun leavesRoomForPunctuationBeyondTheEndsOfTheLines() {
        val notched = Screen(width = 892f, height = 412f, right = 47f, bottom = 24f)
        for (screen in screens + notched) {
            for (size in sizes + listOf(48f, 64f, 100f)) {
                val name = "$size on ${screen.width}"
                val mark = size * 3 / 2
                val page = screen.vertical(size)
                val bottom = page.top + page.characters * size * 3 + mark
                assertTrue(name, bottom <= (screen.height - screen.bottom) * 3 + 0.01f)

                for (characters in listOf(screen.horizontal(size).characters, screen.scroll(size).characters)) {
                    val right = (screen.width * 3 + characters * size * 3) / 2 + mark
                    assertTrue(name, right <= (screen.width - screen.right) * 3 + 0.01f)
                }
            }
        }
    }

    @Test
    fun startsTheLinesAtTheSameHeightForEveryFontSizeOnAPhone() {
        for (screen in screens) assertEquals(1, sizes.map { screen.vertical(it).top }.distinct().size)
    }

    /** The frame that [policy] gives for [space], as the numbers of characters and lines, the left, and the top. */
    private fun frameOf(policy: ReaderFramePolicy, space: ReaderSpace, scrolls: Boolean): List<Number> = with(policy) {
        if (scrolls) {
            density.scrollFrame(space).run { listOf(characters, top) }
        } else {
            density.pageFrame(space).run { listOf(characters, lines, left, top) }
        }
    }

    @Test
    fun theMarginsAndTheLongestLinesAreThoseThatAreGiven() {
        val policy = ReaderFramePolicy.withMargins(10.dp, 20.dp, 30, 15, 200.dp)
        val phone = Screen(width = 420f, height = 900f)
        val vertical = phone.space(WritingMode.VerticalRl, 20f)
        assertEquals(listOf(30, 12, 13f * 3, 20f * 3), frameOf(policy, vertical, scrolls = false).rounded())
        val horizontal = phone.space(WritingMode.HorizontalTb, 20f)
        assertEquals(listOf(15, 25, 60f * 3, 40f * 3), frameOf(policy, horizontal, scrolls = false).rounded())
        assertEquals(listOf(10, 40f * 3), frameOf(policy, horizontal, scrolls = true).rounded())
        val notched = Screen(width = 420f, height = 900f, left = 40f).space(WritingMode.VerticalRl, 20f)
        assertTrue((frameOf(policy, notched, scrolls = false)[2] as Float) >= 50f * 3)
        val without = ReaderFramePolicy.withMargins(0.dp, 0.dp)
        assertEquals(listOf(44, 12, 13f * 3, 0f), frameOf(without, vertical, scrolls = false).rounded())
    }

    private fun List<Number>.rounded() = map { if (it is Float) (it * 100).roundToInt() / 100f else it }

    @Test
    fun equalMarginsAreEqualPolicies() {
        assertEquals(ReaderFramePolicy.Default, ReaderFramePolicy.withMargins())
        assertEquals(ReaderFramePolicy.withMargins(8.dp), ReaderFramePolicy.withMargins(8.dp))
        assertNotEquals(ReaderFramePolicy.withMargins(8.dp), ReaderFramePolicy.withMargins(9.dp))
        for (make in listOf(
            { ReaderFramePolicy.withMargins((-1).dp) },
            { ReaderFramePolicy.withMargins(vertical = Dp.Unspecified) },
            { ReaderFramePolicy.withMargins(maxVerticalCharacters = 0) }
        )) {
            assertThrows(IllegalArgumentException::class.java) { make() }
        }
    }

    @Test
    fun aLineStaysInALowSpace() {
        for (policy in listOf(ReaderFramePolicy.Default, ReaderFramePolicy.withMargins(8.dp, 8.dp))) {
            for (height in 20..200) {
                val screen = Screen(width = 300f, height = height + 30f, top = 20f, bottom = 10f)
                val tops =
                    listOf(
                        frameOf(policy, screen.space(WritingMode.VerticalRl, 20f), scrolls = false),
                        frameOf(policy, screen.space(WritingMode.HorizontalTb, 20f), scrolls = false),
                        frameOf(policy, screen.space(WritingMode.HorizontalTb, 20f), scrolls = true)
                    ).map { it.last() as Float / 3 }
                for (top in tops) {
                    assertTrue("$height $top", top >= 20f - 0.01f && top + 20f <= 20f + height + 0.01f)
                }
            }
        }
    }

    @Test
    fun onlyTheCoveredPartsOfTheViewAreInsets() {
        val bars = Insets.of(0, 40, 0, 24)
        assertEquals(bars, bars.within(Rect(0, 0, 400, 800), windowWidth = 400, windowHeight = 800))
        assertEquals(Insets.NONE, bars.within(Rect(0, 40, 400, 776), windowWidth = 400, windowHeight = 800))
        assertEquals(Insets.of(0, 10, 0, 4), bars.within(Rect(0, 30, 400, 780), windowWidth = 400, windowHeight = 800))
    }

    @Test
    fun aWindowThatMovesUpForTheKeyboardDoesNotMoveTheView() {
        val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
        val view = View(activity)
        activity.setContentView(FrameLayout(activity).apply { addView(view, LayoutParams(200, 100, Gravity.CENTER)) })
        shadowOf(Looper.getMainLooper()).idle()
        val before = view.boundsInRoot()
        assertEquals(200, before.width())
        assertTrue(before.top > 0)

        ReflectionHelpers.setField(view.rootView.parent, "mCurScrollY", 300)
        assertEquals(before.top - 300, IntArray(2).also(view::getLocationInWindow)[1])
        assertEquals(before, view.boundsInRoot())
    }
}
