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
        val application = application as AozoraApplication
        setContent { AozoraApp(application.catalogs, application.settings) }
    }
}
