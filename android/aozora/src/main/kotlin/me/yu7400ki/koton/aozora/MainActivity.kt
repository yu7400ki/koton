package me.yu7400ki.koton.aozora

import android.content.Context
import android.content.res.Configuration
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import java.util.Locale
import me.yu7400ki.koton.aozora.ui.AozoraApp

class MainActivity : ComponentActivity() {
    override fun attachBaseContext(base: Context) {
        super.attachBaseContext(base)
        // Devices in another language would take the Chinese forms of the characters.
        applyOverrideConfiguration(Configuration().apply { setLocale(Locale.JAPAN) })
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent { AozoraApp(application as AozoraApplication) }
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        // The bars of the system follow a change between the light and the dark colors.
        enableEdgeToEdge()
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
