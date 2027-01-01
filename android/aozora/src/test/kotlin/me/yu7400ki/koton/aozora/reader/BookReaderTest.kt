package me.yu7400ki.koton.aozora.reader

import android.accessibilityservice.AccessibilityServiceInfo
import android.os.Bundle
import android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
import android.view.accessibility.AccessibilityManager
import android.widget.Magnifier
import androidx.activity.ComponentActivity
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.TouchInjectionScope
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pressKey
import androidx.lifecycle.Lifecycle
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.aozora.library.Library
import me.yu7400ki.koton.aozora.library.LibraryDatabase
import me.yu7400ki.koton.aozora.library.PageColor
import me.yu7400ki.koton.aozora.library.Place
import me.yu7400ki.koton.aozora.library.ReaderSettings
import me.yu7400ki.koton.compose.ReaderMode
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.Implementation
import org.robolectric.annotation.Implements

/** A magnifier that shows nothing. The tests have no surface to magnify. */
@Implements(Magnifier::class)
class NoMagnifier {
    @Implementation
    fun show(sourceX: Float, sourceY: Float) = Unit

    @Implementation
    fun show(sourceX: Float, sourceY: Float, x: Float, y: Float) = Unit

    @Implementation
    fun update() = Unit

    @Implementation
    fun dismiss() = Unit
}

/** Uses the gestures and the time of the reader on a screen of 400 by 800 dp on which a dp is a pixel. */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w400dp-h800dp-mdpi", shadows = [NoMagnifier::class])
class BookReaderTest {
    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    private val context = RuntimeEnvironment.getApplication()
    private val scope = CoroutineScope(Job() + Dispatchers.Unconfined)
    private val database = LibraryDatabase(context)
    private val library = runBlocking { Library.read(database, scope, Dispatchers.Unconfined) }
    private val pages = openWork(context, isContinuous = false)
    private val scroll = openWork(context, isContinuous = true)
    private val read = pages.text.placeAt(TextPosition(100, 0))

    /** The number of the paragraph at the place. */
    private val number = Regex("第(\\d+)段落").find(read.quote)!!.groupValues[1].toInt()
    private val saved: Place? get() = library.records[WORK.id]?.place

    private var settings by mutableStateOf(ReaderSettings(fontSize = 20))

    /** The font sizes that were given to be saved. */
    private val sizes = mutableListOf<Int?>()
    private var hasScreenReader by mutableStateOf(false)

    /** The numbers of the readers on the screen. */
    private var readers by mutableStateOf(listOf(1))

    @Before
    fun openAtThePlace() {
        library.open(WORK)
        library.saveProgress(WORK.id, read, pages.text.length)
    }

    @After
    fun close() {
        scope.cancel()
        database.close()
    }

    private fun show(mode: ReaderMode = ReaderMode.VerticalPages) {
        settings = settings.copy(mode = mode)
        compose.setContent {
            for (reader in readers) {
                key(reader) {
                    BookReader(
                        if (mode == ReaderMode.HorizontalScroll) scroll else pages,
                        read.position,
                        library,
                        mode,
                        settings,
                        onChange = {
                            sizes += it.fontSize
                            settings = it
                        },
                        hasScreenReader,
                        isSlow = false,
                        next = null,
                        onReadNext = {},
                        onBack = {}
                    )
                }
            }
        }
        waitUntil { compose.shownNumbers().isNotEmpty() }
    }

    private fun waitUntil(condition: () -> Boolean) {
        compose.waitUntil(10_000) {
            compose.waitForIdle()
            condition()
        }
        compose.waitForIdle()
    }

    private fun touch(block: TouchInjectionScope.() -> Unit) {
        compose.onRoot().performTouchInput(block)
        compose.waitForIdle()
    }

    /** Puts two fingers at a distance of 200 pixels from each other. */
    private fun TouchInjectionScope.putFingers() {
        down(0, center - Offset(0f, 100f))
        down(1, center + Offset(0f, 100f))
    }

    /** Moves the two fingers until their distance is 200 pixels times [ratio]. */
    private fun TouchInjectionScope.spread(ratio: Float) {
        for (step in 1..5) {
            val distance = 100f * (1 + (ratio - 1) * step / 5)
            updatePointerTo(0, center - Offset(0f, distance))
            updatePointerTo(1, center + Offset(0f, distance))
            move()
        }
    }

    /** Moves both fingers by [distance] pixels. */
    private fun TouchInjectionScope.slide(distance: Offset) = repeat(5) {
        updatePointerBy(0, distance / 5f)
        updatePointerBy(1, distance / 5f)
        move()
    }

    private fun TouchInjectionScope.liftFingers() {
        up(1)
        up(0)
    }

    private fun pinch(ratio: Float) = touch {
        putFingers()
        spread(ratio)
        liftFingers()
    }

    @Test
    fun twoFingersChangeTheSizeAndSaveTheLastOne() {
        show()
        val before = compose.shownNumbers()
        touch {
            putFingers()
            spread(1.76f)
        }
        compose.onNodeWithText("32").assertIsDisplayed()
        waitUntil { compose.shownNumbers().size < before.size }
        assertEquals(emptyList<Int?>(), sizes)
        touch { liftFingers() }
        compose.onNodeWithText("32").assertDoesNotExist()
        assertEquals(listOf(32), sizes)
        assertTrue(compose.shownNumbers().size < before.size)
        assertTrue(number in compose.shownNumbers())
        assertEquals(read, saved)

        pinch(20 / 32f / 1.1f)
        assertEquals(listOf(32, 20), sizes)
        waitUntil { compose.shownNumbers() == before }
        assertEquals(read, saved)
    }

    @Test
    fun theSizeStaysInItsRange() {
        show()
        touch {
            putFingers()
            spread(3.5f)
        }
        compose.onNodeWithText("32").assertIsDisplayed()
        touch { spread(0.3f) }
        compose.onNodeWithText("14").assertIsDisplayed()
        touch { liftFingers() }
        assertEquals(listOf(14), sizes)
    }

    @Test
    fun aSmallChangeOfTheDistanceChangesNothing() {
        show()
        for (ratio in listOf(1.08f, 0.93f)) pinch(ratio)
        assertEquals(emptyList<Int?>(), sizes)
        // The fingers are no tap in the middle either.
        compose.onNodeWithText("表示").assertDoesNotExist()
    }

    @Test
    fun aGestureThatTheSystemTakesReturnsToTheSizeOfBefore() {
        show()
        val before = compose.shownNumbers()
        touch {
            putFingers()
            spread(1.76f)
        }
        waitUntil { compose.shownNumbers().size < before.size }
        touch { cancel() }
        compose.onNodeWithText("32").assertDoesNotExist()
        waitUntil { compose.shownNumbers() == before }
        assertEquals(emptyList<Int?>(), sizes)
    }

    @Test
    fun twoFingersFromABookmarkLeaveTheSavedPlace() = checkFromABookmark(ReaderMode.VerticalPages)

    @Test
    fun twoFingersFromABookmarkInScrolledTextLeaveTheSavedPlace() = checkFromABookmark(ReaderMode.HorizontalScroll)

    @Test
    fun aSecondFingerThatReturnsASwipeFromABookmarkLeavesTheSavedPlace() {
        openBookmark(ReaderMode.VerticalPages)
        val number = compose.shownNumbers().first()
        returnSwipe()
        assertEquals(1, sizes.size)
        assertTrue(number in compose.shownNumbers().let { it.first() - 1..it.last() })
        assertEquals(read, saved)
    }

    private fun openBookmark(mode: ReaderMode) {
        library.addBookmark(WORK.id, pages.text.placeAt(TextPosition(20, 0)), "挟んだ文")
        show(mode)
        touch { click() }
        waitUntil { compose.onAllNodes(hasText("しおり")).fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("しおり").performClick()
        waitUntil { compose.onAllNodes(hasText("挟んだ文")).fetchSemanticsNodes().isNotEmpty() }
        compose.onNodeWithText("挟んだ文").performClick()
        waitUntil { compose.shownNumbers().firstOrNull() in 15..25 }
        waitUntil { compose.onAllNodes(hasText("挟んだ文")).fetchSemanticsNodes().isEmpty() }
    }

    private fun checkFromABookmark(mode: ReaderMode) {
        openBookmark(mode)
        val number = compose.shownNumbers().first()
        for (ratio in listOf(1.76f, 0.4f, 1.5f)) {
            pinch(ratio)
            assertTrue(number in compose.shownNumbers().let { it.first() - 1..it.last() })
            assertEquals(read, saved)
        }
        assertEquals(3, sizes.size)
        if (mode == ReaderMode.VerticalPages) {
            touch { click(Offset(20f, 400f)) }
        } else {
            touch {
                down(center)
                repeat(5) { moveBy(Offset(0f, -60f)) }
                up()
            }
        }
        waitUntil { saved != read }
        assertTrue(saved!!.position < read.position)
    }

    /** Swipes a page with a finger, and moves a second one away from it before the page has turned. */
    private fun returnSwipe() = touch {
        down(0, Offset(100f, 400f))
        repeat(10) { moveBy(0, Offset(25f, 0f)) }
        down(1, Offset(350f, 600f))
        repeat(4) { moveBy(1, Offset(0f, 40f)) }
        liftFingers()
    }

    @Test
    fun aSecondFingerReturnsASwipeToItsPage() {
        show()
        returnSwipe()
        assertTrue(sizes.single()!! > 20)
        assertTrue(number in compose.shownNumbers())
        assertEquals(read, saved)
    }

    /** The middle of the first character of a paragraph of scrolled text. */
    private fun firstCharacter(): Offset =
        compose.onAllNodes(hasText("段落の文", substring = true))[1].fetchSemanticsNode().boundsInRoot.topLeft +
            Offset(30f, 15f)

    /** Puts a second finger below the first one, which is on [place], and moves it away. */
    private fun TouchInjectionScope.addFinger(place: Offset) {
        down(1, place + Offset(0f, 200f))
        repeat(5) { moveBy(1, Offset(0f, 40f)) }
        liftFingers()
    }

    @Test
    fun aSecondFingerLeavesASelectionThatBegan() {
        show(ReaderMode.HorizontalScroll)
        val character = firstCharacter()
        touch {
            down(0, character)
            advanceEventTime(viewConfiguration.longPressTimeoutMillis + 100)
            move()
        }
        touch { addFinger(character) }
        assertEquals(emptyList<Int?>(), sizes)
    }

    @Test
    fun aSecondFingerLeavesTheHandleOfASelection() {
        show(ReaderMode.HorizontalScroll)
        touch { longClick(firstCharacter()) }
        val handle = firstCharacter() + Offset(10f, 20f)
        touch {
            down(0, handle)
            addFinger(handle)
        }
        assertEquals(emptyList<Int?>(), sizes)
    }

    @Test
    fun twoFingersChangeNothingAtTheEndOfTheWork() {
        show()
        touch { click() }
        compose
            .onNode(hasContentDescription("ページ") and SemanticsMatcher.keyIsDefined(SemanticsActions.SetProgress))
            .performSemanticsAction(SemanticsActions.SetProgress) { it(1_000f) }
        waitUntil { 200 in compose.shownNumbers() }
        touch { click() }
        touch { click(Offset(20f, 400f)) }
        waitUntil { compose.onAllNodes(hasText("読み終えました")).fetchSemanticsNodes().isNotEmpty() }
        assertFalse(staysOn)
        pinch(2f)
        assertEquals(emptyList<Int?>(), sizes)
    }

    @Test
    fun twoFingersScrollTheTextWithoutTheSetting() {
        settings = settings.copy(pinchesFontSize = false)
        show(ReaderMode.HorizontalScroll)
        val before = compose.shownNumbers()
        pinch(2f)
        touch {
            putFingers()
            slide(Offset(0f, -250f))
            liftFingers()
        }
        assertTrue(compose.shownNumbers().first() > before.first())
        assertEquals(emptyList<Int?>(), sizes)
    }

    @Test
    fun twoFingersTurnThePageWithAScreenReader() {
        hasScreenReader = true
        show()
        val before = compose.shownNumbers()
        touch {
            putFingers()
            slide(Offset(250f, 0f))
            liftFingers()
        }
        waitUntil { compose.shownNumbers().first() > before.last() - 1 }
        assertEquals(emptyList<Int?>(), sizes)
    }

    @Test
    fun aScreenReaderReadsTheAuthorBeforeTheButtonForABookmark() {
        val manager = shadowOf(context.getSystemService(AccessibilityManager::class.java))
        manager.setEnabledAccessibilityServiceList(listOf(AccessibilityServiceInfo()))
        manager.setEnabled(true)
        hasScreenReader = true
        show()
        val author = compose.onNodeWithText(WORK.authors).fetchSemanticsNode()
        val button = compose.onNodeWithContentDescription("しおりを挟む").fetchSemanticsNode()
        val provider = (author.root as ViewRootForTest).view.accessibilityNodeProvider
        val info = provider.createAccessibilityNodeInfo(author.id)!!
        // Compose has this name for its tests.
        val next = "android.view.accessibility.extra.EXTRA_DATA_TEST_TRAVERSALBEFORE_VAL"
        provider.addExtraDataToAccessibilityNodeInfo(author.id, info, next, Bundle())
        assertEquals(button.id, info.extras.getInt(next))
    }

    private val staysOn: Boolean get() = compose.activity.window.attributes.flags and FLAG_KEEP_SCREEN_ON != 0

    private fun wait(part: Double) = compose.mainClock.advanceTimeBy((SCREEN_ON_TIME * part).inWholeMilliseconds)

    @Test
    fun everyUseKeepsTheScreenOnForTenMinutes() {
        show()
        compose.mainClock.autoAdvance = false
        assertEquals(10, SCREEN_ON_TIME.inWholeMinutes)
        val uses =
            mapOf(
                "start" to {},
                "touch" to { compose.onRoot().performTouchInput { click() } },
                "key" to { compose.onRoot().performKeyInput { pressKey(Key.ShiftLeft) } },
                "setting" to { settings = settings.copy(pageColor = PageColor.Black) },
                // A screen reader moves the text without a touch on it.
                "place" to {
                    compose
                        .onNode(
                            hasContentDescription("ページ") and
                                SemanticsMatcher.keyIsDefined(SemanticsActions.SetProgress)
                        ).performSemanticsAction(SemanticsActions.SetProgress) { it(1f) }
                }
            )
        for ((name, use) in uses) {
            use()
            Snapshot.sendApplyNotifications()
            wait(0.01)
            assertTrue(name, staysOn)
            wait(0.9)
            assertTrue(name, staysOn)
            wait(0.2)
            assertFalse(name, staysOn)
        }
    }

    @Test
    fun theScreenIsLeftToTheDeviceWithoutTheSetting() {
        settings = settings.copy(keepsScreenOn = false)
        show()
        touch { click() }
        assertFalse(staysOn)
        settings = settings.copy(keepsScreenOn = true)
        compose.waitForIdle()
        assertTrue(staysOn)
    }

    @Test
    fun theScreenIsLeftToTheDeviceAfterTheReaderCloses() {
        show()
        for (leaves in listOf(false, true)) {
            if (leaves) {
                compose.activityRule.scenario.moveToState(Lifecycle.State.CREATED)
                compose.activityRule.scenario.moveToState(Lifecycle.State.RESUMED)
            }
            waitUntil { staysOn }
            readers = emptyList()
            compose.waitForIdle()
            assertFalse("$leaves", staysOn)
            readers = listOf(1)
            compose.waitForIdle()
        }
        // The next work takes the place of this one.
        waitUntil { staysOn }
        val count = compose.shownNumbers().size
        readers = listOf(1, 2)
        waitUntil { compose.shownNumbers().size == 2 * count }
        readers = listOf(2)
        compose.waitForIdle()
        assertTrue(staysOn)
    }
}
