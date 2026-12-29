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
        val document = buildDocument { paragraph("一") }

        assertEquals(buildDocument { paragraph("一") }, document)
        assertEquals(TextPosition.Start, TextPosition(0, 0))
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
