package me.yu7400ki.koton.aozora

import android.content.Context
import android.content.res.Configuration
import android.graphics.Color
import android.os.Bundle
import android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
import android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import java.util.Locale
import me.yu7400ki.koton.aozora.ui.AozoraApp

class MainActivity : ComponentActivity() {
    /** Whether the screen on top is dark. The icons in the bars of the system are readable on it. */
    var isScreenDark = false
        set(value) {
            field = value
            val lightBars = APPEARANCE_LIGHT_STATUS_BARS or APPEARANCE_LIGHT_NAVIGATION_BARS
            window.insetsController?.setSystemBarsAppearance(if (value) 0 else lightBars, lightBars)
        }

    override fun attachBaseContext(base: Context) {
        super.attachBaseContext(base)
        // Devices in another language would take the Chinese forms of the characters.
        applyOverrideConfiguration(Configuration().apply { setLocale(Locale.JAPAN) })
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        setTheme(R.style.App)
        super.onCreate(savedInstanceState)
        // The library sets the icons again when its view gets a configuration, also one without a change.
        val style = SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT) { isScreenDark }
        enableEdgeToEdge(style, style)
        setContent { AozoraApp(application as AozoraApplication) }
    }

    override fun onStop() {
        super.onStop()
        (application as AozoraApplication).library?.writeAgain()
    }

    override fun onStart() {
        super.onStart()
        (application as AozoraApplication).refresh()
    }
}
