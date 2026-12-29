package me.yu7400ki.koton.sample

import android.app.Activity
import android.os.Bundle
import android.widget.TextView
import me.yu7400ki.koton.Koton

class MainActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(TextView(this).apply { text = "koton ${Koton.isAvailable}" })
    }
}
