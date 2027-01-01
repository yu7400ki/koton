package me.yu7400ki.koton.aozora.reader

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.unit.Density
import me.yu7400ki.koton.aozora.library.PageColor
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class FootLineTest {
    @get:Rule
    val compose = createComposeRule()

    private var fontScale by mutableFloatStateOf(1f)

    /** Returns the number of the rows of pixels that the characters take. */
    private fun heightOfCharacters(scale: Float): Int {
        fontScale = scale
        val pixels = compose.onRoot().captureToImage().toPixelMap()
        val background = pixels[0, 0]
        return (0 until pixels.height).count { y ->
            (pixels.width / 2 until pixels.width).any {
                pixels[it, y] !=
                    background
            }
        }
    }

    @Test
    fun showsWholeCharactersAtEachFontScale() {
        val colors = PageColor.White.readerColors
        compose.setContent {
            CompositionLocalProvider(LocalDensity provides Density(4f, fontScale)) {
                Box(Modifier.fillMaxSize().background(colors.background)) {
                    FootLine("888", colors, Modifier.align(Alignment.BottomCenter))
                }
            }
        }
        val usual = heightOfCharacters(1f)
        val greatest = heightOfCharacters(1.3f)
        assertTrue("$usual $greatest", greatest > usual)
        for (scale in listOf(1.8f, 2f)) assertEquals(greatest, heightOfCharacters(scale))
    }
}
