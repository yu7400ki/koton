package me.yu7400ki.koton.aozora.ui

import android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
import android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
import androidx.activity.compose.LocalActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.key
import androidx.compose.ui.platform.LocalConfiguration

/** Makes the icons in the bars of the system readable on a [dark] or a light screen. */
@Composable
fun SystemBarsAppearance(dark: Boolean) {
    val window = LocalActivity.current?.window
    // The activity sets the icons for its own theme when the configuration changes.
    key(LocalConfiguration.current) {
        SideEffect {
            // Before Android 15, enableEdgeToEdge does not change the icons of a window whose controller has set them.
            val lightBars = APPEARANCE_LIGHT_STATUS_BARS or APPEARANCE_LIGHT_NAVIGATION_BARS
            window?.insetsController?.setSystemBarsAppearance(if (dark) 0 else lightBars, lightBars)
        }
    }
}
