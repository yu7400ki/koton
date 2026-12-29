package me.yu7400ki.koton

import org.junit.Assert.assertTrue
import org.junit.Test

class NativeLibraryTest {
    @Test
    fun loads() {
        assertTrue(Koton.isAvailable)
    }
}
