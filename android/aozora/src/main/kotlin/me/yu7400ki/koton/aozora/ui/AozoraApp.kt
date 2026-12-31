package me.yu7400ki.koton.aozora.ui

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.ui.NavDisplay

@Composable
fun AozoraApp() {
    AozoraTheme {
        Surface(Modifier.fillMaxSize()) {
            NavDisplay(listOf("discover")) { key ->
                NavEntry(key) { Text("さがす", Modifier.safeDrawingPadding()) }
            }
        }
    }
}
