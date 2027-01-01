package me.yu7400ki.koton.aozora.reader

import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import me.yu7400ki.koton.aozora.R
import me.yu7400ki.koton.aozora.library.PageColor
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w400dp-h800dp-mdpi")
class ReaderControlsTest {
    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    private var areShown by mutableStateOf(false)

    private fun setShown(isShown: Boolean) {
        areShown = isShown
        Snapshot.sendApplyNotifications()
    }

    /** Shows the bars, and returns how far each one springs past its place. */
    private fun springs(): Pair<Float, Float> {
        setShown(true)
        compose.mainClock.advanceTimeBy(100)
        val places =
            List(60) {
                compose.mainClock.advanceTimeByFrame()
                val back = compose.onNodeWithContentDescription("戻る").fetchSemanticsNode().positionInRoot.y
                val action = compose.onNodeWithText("操作").fetchSemanticsNode().positionInRoot.y
                back to action
            }
        val (back, action) = places.last()
        return places.maxOf { it.first } - back to action - places.minOf { it.second }
    }

    @Test
    fun aBarThatComesBackAtOnceMovesLikeTheFirstTime() {
        compose.mainClock.autoAdvance = false
        compose.setContent {
            ReaderTheme(PageColor.White) {
                Box(Modifier.fillMaxSize()) {
                    ReaderTopBar(areShown, WORK, null, {}, {}, {})
                    val actions = listOf(ReaderAction("操作", R.drawable.icon_search) {})
                    ReaderPanel(areShown, null, false, true, { "" }, Color.White, actions, {}, {})
                }
            }
        }
        val first = springs()
        assertTrue("$first", first.first > 1 && first.second > 1)
        setShown(false)
        // The bars are out of the screen, and their springs are not at rest yet.
        compose.mainClock.advanceTimeBy(250)
        val second = springs()
        assertEquals(first.first, second.first, 1f)
        assertEquals(first.second, second.second, 1f)
    }
}
