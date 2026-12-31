package me.yu7400ki.koton.aozora.reader

import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialExpressiveTheme
import androidx.compose.material3.MotionScheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import me.yu7400ki.koton.aozora.library.PageColor
import me.yu7400ki.koton.compose.ReaderColors

/** The theme of the controls of the reader, which have the hue of the page and not that of the wallpaper. */
@Composable
internal fun ReaderTheme(page: PageColor, content: @Composable () -> Unit) {
    MaterialExpressiveTheme(page.colorScheme, MotionScheme.expressive(), content = content)
}

/** The colors of the text on the page. */
internal val PageColor.readerColors: ReaderColors
    get() = when (this) {
        PageColor.White -> ReaderColors(text = Color(0xFF1D1B1A), background = Color.White)
        PageColor.Sepia -> ReaderColors(text = Color(0xFF2A2522), background = Color(0xFFFBF7EE))
        PageColor.Black -> ReaderColors(text = Color(0xFFD9D0CB), background = Color(0xFF141110))
    }

private val PageColor.colorScheme: ColorScheme
    get() = when (this) {
        PageColor.White -> white
        PageColor.Sepia -> sepia
        PageColor.Black -> black
    }

private val white =
    lightColorScheme(
        primary = Color(0xFF9A4523),
        onPrimary = Color.White,
        secondaryContainer = Color(0xFFF0DCD2),
        onSecondaryContainer = Color(0xFF2C1610),
        surface = Color(0xFFFEFDFC),
        onSurface = Color(0xFF1F1C1A),
        onSurfaceVariant = Color(0xFF4E4945),
        surfaceContainerLow = Color(0xFFF8F6F3),
        surfaceContainer = Color(0xFFF4F1ED),
        surfaceContainerHigh = Color(0xFFECE8E3),
        surfaceContainerHighest = Color(0xFFE4DFD9),
        inverseSurface = Color(0xFF33302D),
        inverseOnSurface = Color(0xFFF4F1ED),
        outline = Color(0xFF7B746E),
        outlineVariant = Color(0xFFCCC6BF)
    )

private val sepia =
    lightColorScheme(
        primary = Color(0xFF6B4A1F),
        onPrimary = Color.White,
        secondaryContainer = Color(0xFFEBD3A0),
        onSecondaryContainer = Color(0xFF2F250E),
        surface = Color(0xFFFBF7EE),
        onSurface = Color(0xFF2A2522),
        onSurfaceVariant = Color(0xFF5B5040),
        surfaceContainerLow = Color(0xFFF8F2E6),
        surfaceContainer = Color(0xFFF4ECDC),
        surfaceContainerHigh = Color(0xFFEFE6D2),
        surfaceContainerHighest = Color(0xFFEADFC7),
        inverseSurface = Color(0xFF353025),
        inverseOnSurface = Color(0xFFF4EEE0),
        outline = Color(0xFF7E735D),
        outlineVariant = Color(0xFFD1C6AE)
    )

private val black =
    darkColorScheme(
        primary = Color(0xFFFFB59B),
        onPrimary = Color(0xFF55200A),
        secondaryContainer = Color(0xFF704836),
        onSecondaryContainer = Color(0xFFFFDBCF),
        surface = Color(0xFF231A16),
        onSurface = Color(0xFFF1DFD9),
        onSurfaceVariant = Color(0xFFD8C2BB),
        surfaceContainerLow = Color(0xFF231A16),
        surfaceContainer = Color(0xFF271D1A),
        surfaceContainerHigh = Color(0xFF322824),
        surfaceContainerHighest = Color(0xFF3D322F),
        inverseSurface = Color(0xFFF1DFD9),
        inverseOnSurface = Color(0xFF392E2B),
        outline = Color(0xFFA08D86),
        outlineVariant = Color(0xFF53433E)
    )
