package me.yu7400ki.koton.compose

import android.util.Log
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import me.yu7400ki.koton.KotonException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.shadows.ShadowLog

/** Tests what a reader writes into the log when it cannot show its text. */
class FailureLogTest : ReaderTest() {
    private fun logged(): List<String> = ShadowLog.getLogsForTag("koton").map {
        assertEquals(Log.ERROR, it.type)
        it.msg
    }

    /** Asserts that the log has [count] entries about the unit of the font size. */
    private fun assertLogged(count: Int) {
        val messages = logged()
        assertEquals(count, messages.size)
        assertTrue("$messages", messages.all { "InvalidOption" in it && "fontSize" in it })
    }

    @Test
    fun aFontSizeInAnotherUnitIsLoggedOnce() {
        style = ReaderStyle(fontSize = 1.em)
        val state = show()
        assertEquals(ReaderStatus.Failed, state.status)
        assertLogged(1)
        change { style = ReaderStyle(fontSize = TextUnit.Unspecified) }
        change { style = ReaderStyle(ReaderMode.HorizontalPages, fontSize = 2.em) }
        change { state.retry() }
        assertLogged(1)
        change { style = ReaderStyle(fontSize = 20.sp) }
        assertEquals(ReaderStatus.Ready, state.status)
        change { style = ReaderStyle(fontSize = 1.em) }
        assertLogged(2)
    }

    @Test
    fun theMessageOfAnInternalErrorIsNotLogged() {
        typesetter.failure = KotonException(KotonException.Reason.Internal, "inside of `霧が晴れた`")
        show()
        val message = logged().single()
        assertTrue(message, "Internal" in message)
        assertFalse(message, "霧が晴れた" in message)
    }
}
