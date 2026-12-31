package me.yu7400ki.koton.compose

import android.os.Looper
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performTouchInput
import java.util.Collections
import me.yu7400ki.koton.NotePlacement
import me.yu7400ki.koton.buildDocument
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Lays text out on the thread of the library, as in an app, so that every layout arrives after some frames. */
@RunWith(RobolectricTestRunner::class)
class BackgroundLayoutTest {
    @get:Rule
    val composeRule = createComposeRule()

    private val document =
        buildDocument {
            val note = note("短い注。")
            paragraph {
                text("本文")
                noteMark("※", note)
                text("の続き。")
            }
        }
    private val state = DocumentReaderState("text")

    private fun awaitText() {
        composeRule.waitUntil("The text is laid out", 10_000) {
            composeRule.waitForIdle()
            state.status == ReaderStatus.Ready
        }
    }

    private fun openNote() {
        val mark = checkNotNull(state.layout).noteMarks.single().rect
        val point = Offset(mark.centerX(), mark.centerY()) + checkNotNull(state.layoutOrigin)
        composeRule.onNodeWithTag("reader").performTouchInput { click(point) }
        composeRule.waitUntil("The note is laid out", 10_000) {
            composeRule.onAllNodes(hasText("短い注。")).fetchSemanticsNodes().isNotEmpty()
        }
    }

    private val dialogs get() = composeRule.onAllNodes(isDialog()).fetchSemanticsNodes()

    @Test
    @Config(qualifiers = "ja")
    fun aNoteIsInAWindowThatDoesNotGrowWithItsText() {
        composeRule.setContent {
            DocumentReader(
                document,
                TestFont(),
                Modifier.fillMaxSize().testTag("reader"),
                state,
                style = ReaderStyle(notePlacement = NotePlacement.Hidden),
                contentInsets = WindowInsets(0)
            )
        }
        awaitText()
        val size = composeRule.onNodeWithTag("reader").fetchSemanticsNode().size
        openNote()
        assertEquals(size, dialogs.single().size)
        composeRule.onNodeWithText("注を閉じる").assertIsDisplayed()

        composeRule.onNodeWithText("短い注。").performTouchInput { click() }
        composeRule.waitForIdle()
        assertEquals(1, dialogs.size)
        composeRule.onNode(isDialog()).performTouchInput { click(Offset(4f, 4f)) }
        composeRule.waitForIdle()
        assertEquals("A tap beside the panel closes the note", 0, dialogs.size)
    }

    /** A test of an app composes on the main thread and goes on in a coroutine on the thread that it was resumed on. */
    @Test
    fun aLayoutIsShownOnTheMainThread() {
        val threads = Collections.synchronizedSet(mutableSetOf<Thread>())
        val observer = Snapshot.registerGlobalWriteObserver { threads += Thread.currentThread() }
        composeRule.setContent { DocumentReader(document, TestFont(), state = state) }
        awaitText()
        observer.dispose()
        assertEquals(setOf(Looper.getMainLooper().thread), threads)
    }
}
