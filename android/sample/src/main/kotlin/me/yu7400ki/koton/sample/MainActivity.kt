package me.yu7400ki.koton.sample

import android.app.Activity
import android.graphics.Color
import android.os.Bundle
import android.widget.FrameLayout
import kotlin.concurrent.thread
import me.yu7400ki.koton.DocumentLayout

/** Shows a page, and the next one after a click. */
class MainActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        thread {
            val layout = layOutPages(this, "　朝の窓辺で、遠い灯台が静かに時を刻んでいた。\n".repeat(20))
            runOnUiThread { show(layout) }
        }
    }

    private fun show(layout: DocumentLayout) {
        val pageView = PageView(this, layout)
        pageView.setOnClickListener { pageView.page = (pageView.page + 1) % layout.pageCount }
        val content = FrameLayout(this)
        content.fitsSystemWindows = true
        content.setBackgroundColor(Color.WHITE)
        content.addView(pageView)
        setContentView(content)
    }
}
