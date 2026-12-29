package me.yu7400ki.koton

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class WithoutNativeLibraryTest {
    @Test
    fun documentsAndPositionsWork() {
        val document = Document.fromPlainText("一\n二")

        assertEquals(TextPosition(1, 1), document.end)
        assertEquals("一\n二", document.text(PositionRange(TextPosition.Start, document.end)))
        assertEquals(Document(document.blocks).contentKey, document.contentKey)
        assertEquals(document.blocks[1], document.blockAt(TextPosition(9, 0)))
    }

    @Test
    fun fontsCannotBeLoaded() {
        repeat(2) {
            assertFalse(Koton.isAvailable)
            val exception = assertThrows(KotonException::class.java) { loadTestFont() }
            assertEquals(KotonException.Reason.NativeLibraryMissing, exception.reason)
        }
    }
}
