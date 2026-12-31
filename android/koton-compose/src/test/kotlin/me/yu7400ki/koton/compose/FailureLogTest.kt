package me.yu7400ki.koton.compose

import android.util.Log
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import me.yu7400ki.koton.KotonException
import org.junit.Assert.assertEquals
import org.junit.Test
import org.robolectric.shadows.ShadowLog

/** Tests what a reader writes into the log when it cannot show its text. */
class FailureLogTest : ReaderTest() {
    private val unit =
        "The text has no layout: InvalidOption. " +
            "fontSize is in em or unspecified. It has to be in sp, as 20.sp is."

    private fun logged(): List<String> = ShadowLog.getLogsForTag("koton").map {
        assertEquals(Log.ERROR, it.type)
        it.msg
    }

    @Test
    fun aFontSizeInAnotherUnitIsLoggedOnce() {
        style = ReaderStyle(fontSize = 1.em)
        val state = show()
        assertEquals(ReaderStatus.Failed, state.status)
        assertEquals(listOf(unit), logged())
        change { style = ReaderStyle(fontSize = TextUnit.Unspecified) }
        change { style = ReaderStyle(ReaderMode.HorizontalPages, fontSize = 2.em) }
        change { state.retry() }
        assertEquals(listOf(unit), logged())
        change { style = ReaderStyle(fontSize = 20.sp) }
        assertEquals(ReaderStatus.Ready, state.status)
        change { style = ReaderStyle(fontSize = 1.em) }
        assertEquals(listOf(unit, unit), logged())
    }

    @Test
    fun theMessageOfAnInternalErrorIsNotLogged() {
        typesetter.failure = KotonException(KotonException.Reason.Internal, "inside of `霧が晴れた`")
        show()
        assertEquals(listOf("The text has no layout: Internal"), logged())
    }
}
