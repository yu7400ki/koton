package me.yu7400ki.koton.compose

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.Koton
import me.yu7400ki.koton.KotonException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** Tests what an app sees in its tests on the JVM, which cannot load the native library. */
@RunWith(RobolectricTestRunner::class)
class WithoutLibraryTest {
    @get:Rule
    val composeRule = createComposeRule()

    private val document = Document.fromPlainText("港の朝は早い。\n霧が晴れた。")

    @Test
    fun aReaderShowsItsTextAndItsEnd() {
        assertFalse(Koton.isAvailable)
        val state = DocumentReaderState("text")
        val unexpected = mutableListOf<String>()
        composeRule.setContent {
            DocumentReader(
                document,
                TestFont(),
                Modifier.size(400.dp, 800.dp),
                state,
                loading = { unexpected += "loading" },
                failure = { _, _ -> unexpected += "failure" },
                end = { BasicText("次の話") }
            )
        }
        composeRule.onNodeWithText("港の朝は早い。").assertIsDisplayed()
        composeRule.onNodeWithText("霧が晴れた。").assertIsDisplayed()
        assertEquals(ReaderStatus.Substituted, state.status)
        assertNull(state.layout)

        composeRule.runOnIdle { state.requestScrollToEnd() }
        composeRule.onNodeWithText("次の話").assertIsDisplayed()
        assertTrue(state.isAtEnd)
        assertTrue(checkNotNull(state.settled).isAtEnd)
        assertEquals(emptyList<String>(), unexpected)
    }

    @Test
    fun aSampleShowsItsText() {
        composeRule.mainClock.autoAdvance = false
        composeRule.setContent { DocumentSample(document, TestFont(), Modifier.size(200.dp)) }
        composeRule.onNodeWithText("港の朝は早い。").assertIsDisplayed()
    }

    @Test
    fun theDefaultFailureCanBeShownByItself() {
        var retries = 0
        composeRule.setContent {
            Column {
                ReaderDefaults.Failure(
                    KotonException(KotonException.Reason.FontNotFound),
                    retry = { retries += 1 },
                    ReaderDefaults.colors()
                )
            }
        }
        composeRule.onNodeWithText("The font was not found.").assertIsDisplayed()
        composeRule.onNodeWithText("Try again").performClick()
        assertEquals(1, retries)
    }
}
