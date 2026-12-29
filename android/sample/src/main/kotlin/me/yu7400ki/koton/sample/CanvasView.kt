package me.yu7400ki.koton.sample

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.view.View
import androidx.annotation.WorkerThread
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.DocumentPainter
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.LayoutFrame
import me.yu7400ki.koton.LayoutOptions
import me.yu7400ki.koton.LoadedFont
import me.yu7400ki.koton.WritingMode

@WorkerThread
fun layOutPages(context: Context, text: String): DocumentLayout {
    val font = LoadedFont.load(FontSource.asset(context, "KotonTestSerif-Regular.otf"))
    return font.layOut(
        document = Document.fromPlainText(text),
        options = LayoutOptions(fontSize = 48f, lineHeight = 81.6f),
        frame = LayoutFrame.grid(WritingMode.VerticalRl, characters = 30, lines = 12)
    )
}

/** Draws a page inside the padding. The padding has room for the commas and full stops beyond the ends of the lines. */
class PageView(context: Context, private val layout: DocumentLayout) : View(context) {
    private val painter = DocumentPainter(ink = Color.BLACK)
    var page: Int = 0
        set(value) {
            field = value
            invalidate()
        }

    init {
        val padding = (layout.options.fontSize / 2).toInt()
        setPadding(padding, padding, padding, padding)
    }

    override fun onDraw(canvas: Canvas) {
        canvas.translate(paddingLeft.toFloat(), paddingTop.toFloat())
        if (page < layout.pageCount) painter.draw(canvas, layout, layout.linesOf(page))
    }
}
