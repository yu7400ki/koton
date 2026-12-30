package me.yu7400ki.koton.sample

import android.app.Activity
import android.graphics.Color
import android.os.Bundle
import android.widget.FrameLayout
import kotlin.concurrent.thread
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.WritingMode

/** Shows a page, and the next one after a click. The pages with vertical lines are before those with horizontal ones. */
class MainActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        thread {
            val document = documentWithTable()
            val modes = listOf(WritingMode.VerticalRl, WritingMode.HorizontalTb)
            val layouts = modes.map { layOutPages(this, document, it) }
            runOnUiThread { show(layouts) }
        }
    }

    private fun show(layouts: List<DocumentLayout>) {
        val pageView = PageView(this, layouts)
        pageView.setOnClickListener { pageView.page = (pageView.page + 1) % pageView.pageCount }
        val content = FrameLayout(this)
        content.fitsSystemWindows = true
        content.setBackgroundColor(Color.WHITE)
        content.addView(pageView)
        setContentView(content)
    }
}
