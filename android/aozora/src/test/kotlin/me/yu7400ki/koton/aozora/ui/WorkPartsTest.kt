package me.yu7400ki.koton.aozora.ui

import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.ui.graphics.luminance
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

@RunWith(RobolectricTestRunner::class)
class WorkPartsTest {
    @Test
    fun roundsTheLengths() {
        val labels =
            mapOf(
                3 to "約 10 字",
                994 to "約 990 字",
                996 to "約 1000 字",
                9_499 to "約 9000 字",
                9_500 to "約 1 万字",
                12_345 to "約 1.2 万字",
                99_600 to "約 10 万字",
                1_234_567 to "約 123 万字"
            )
        assertEquals(labels, labels.mapValues { lengthLabel(it.key) })
    }

    @Test
    fun hasCoversThatCanBeRead() {
        val context = RuntimeEnvironment.getApplication()
        for (scheme in listOf(dynamicLightColorScheme(context), dynamicDarkColorScheme(context))) {
            for ((paper, ink) in coverColors(scheme)) {
                val (dark, light) = listOf(paper.luminance(), ink.luminance()).sorted()
                val contrast = (light + 0.05) / (dark + 0.05)
                assertTrue("$contrast", contrast >= 4.5)
            }
        }
    }
}
