package me.yu7400ki.koton.pager

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pinch
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Tests a [ReaderPager] with pages that a pinch enlarges. */
class ZoomTest : ReaderPagerTest() {
    private var zoom by mutableFloatStateOf(1f)

    private fun show(zooms: Modifier) {
        val state = newState()
        composeRule.setContent { Pager(state) { page -> Box(zooms.fillMaxSize()) { TestPage("page $page") } } }
        composeRule.waitForIdle()
        stops.clear()
    }

    private fun pinch(from: Float, to: Float) {
        composeRule.onRoot().performTouchInput {
            val near = Offset(width * from, 0f)
            val far = Offset(width * to, 0f)
            pinch(center - near, center - far, center + near, center + far)
        }
        composeRule.waitForIdle()
    }

    @Test
    fun aPageThatTakesTwoFingersLeavesTheSwipesToThePager() {
        show(
            Modifier.pointerInput(Unit) {
                awaitEachGesture {
                    awaitFirstDown(requireUnconsumed = false)
                    do {
                        val event = awaitPointerEvent()
                        if (zoom > 1f || event.changes.count { it.pressed } > 1) {
                            zoom = (zoom * event.calculateZoom()).coerceIn(1f, 4f)
                            event.changes.forEach { it.consume() }
                        }
                    } while (event.changes.any { it.pressed })
                }
            }
        )
        drag(from = 0.2f, to = 0.8f)
        composeRule.waitForIdle()
        assertEquals(listOf("1"), places())
        pinch(from = 0.1f, to = 0.3f)
        assertTrue("$zoom", zoom > 1.5f)
        drag(from = 0.2f, to = 0.8f)
        composeRule.waitForIdle()
        assertEquals("An enlarged page takes the drags", listOf("1"), places())
        userTurnsEnabled = false
        composeRule.waitForIdle()
        tapLeft()
        composeRule.waitForIdle()
        assertEquals(listOf("1"), places())
        userTurnsEnabled = true
        pinch(from = 0.3f, to = 0.05f)
        assertEquals(1f, zoom)
        drag(from = 0.2f, to = 0.8f)
        composeRule.waitForIdle()
        assertEquals(listOf("1", "2"), places())
    }

    @Test
    fun aPageThatTakesEveryDragLeavesNoSwipe() {
        show(Modifier.pointerInput(Unit) { detectTransformGestures { _, _, _, _ -> } })
        drag(from = 0.2f, to = 0.8f)
        composeRule.waitForIdle()
        assertTrue(places().isEmpty())
    }
}
