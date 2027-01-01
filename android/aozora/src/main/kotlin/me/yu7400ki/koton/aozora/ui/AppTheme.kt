package me.yu7400ki.koton.aozora.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialExpressiveTheme
import androidx.compose.material3.MotionScheme
import androidx.compose.material3.Typography
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight

private val AppTypography =
    with(Typography()) {
        copy(
            headlineMediumEmphasized = headlineMediumEmphasized.copy(fontWeight = FontWeight.Bold),
            titleLargeEmphasized = titleLargeEmphasized.copy(fontWeight = FontWeight.Bold),
            titleMediumEmphasized = titleMediumEmphasized.copy(fontWeight = FontWeight.Bold),
            titleSmallEmphasized = titleSmallEmphasized.copy(fontWeight = FontWeight.Bold)
        )
    }

/** The theme of the screens around the reader, in the colors of the wallpaper. */
@Composable
fun AppTheme(dark: Boolean = isSystemInDarkTheme(), content: @Composable () -> Unit) {
    val context = LocalContext.current
    MaterialExpressiveTheme(
        colorScheme = if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context),
        motionScheme = MotionScheme.expressive(),
        typography = AppTypography,
        content = content
    )
}
