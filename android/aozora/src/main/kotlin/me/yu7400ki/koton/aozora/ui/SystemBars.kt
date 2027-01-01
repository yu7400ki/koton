package me.yu7400ki.koton.aozora.ui

import androidx.activity.compose.LocalActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import me.yu7400ki.koton.aozora.MainActivity

/** Makes the icons in the bars of the system readable on a [dark] or a light screen. */
@Composable
fun SystemBarsAppearance(dark: Boolean) {
    val activity = LocalActivity.current as? MainActivity
    SideEffect { activity?.isScreenDark = dark }
}
