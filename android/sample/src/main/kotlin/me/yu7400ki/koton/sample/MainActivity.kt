package me.yu7400ki.koton.sample

import android.app.Activity
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.os.Bundle
import android.view.View
import androidx.annotation.WorkerThread
import kotlin.concurrent.thread
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.DocumentPainter
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.LayoutFrame
import me.yu7400ki.koton.LayoutOptions
import me.yu7400ki.koton.LoadedFont
import me.yu7400ki.koton.WritingMode
import me.yu7400ki.koton.buildDocument

class MainActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        thread {
            val layout = layOutPages(this)
            runOnUiThread { setContentView(PageView(this, layout)) }
        }
    }
}

@WorkerThread
private fun layOutPages(context: Context): DocumentLayout {
    val font = LoadedFont.load(FontSource.asset(context, "KotonTestSerif-Regular.otf"))
    return font.layOut(
        document =
            buildDocument {
                repeat(20) {
                    paragraph {
                        text("　朝の窓辺で、")
                        emphasis("遠い")
                        ruby("灯台", "とうだい")
                        text("が静かに時を刻んでいた。")
                    }
                }
            },
        options = LayoutOptions(fontSize = 48f, lineHeight = 81.6f),
        frame = LayoutFrame.grid(WritingMode.VerticalRl, characters = 30, lines = 12)
    )
}

/** Shows a page of [layout], and the next one after a click. */
private class PageView(context: Context, private val layout: DocumentLayout) : View(context) {
    private val painter = DocumentPainter(ink = Color.BLACK)
    private var page = 0

    init {
        setBackgroundColor(Color.WHITE)
        setOnClickListener {
            page = (page + 1) % layout.pageCount
            invalidate()
        }
    }

    override fun onDraw(canvas: Canvas) {
        canvas.translate((width - layout.pageWidth) / 2, (height - layout.pageHeight) / 2)
        painter.draw(canvas, layout, layout.linesOf(page))
    }
}
