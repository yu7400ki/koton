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
fun layOutPages(context: Context, document: Document, mode: WritingMode): DocumentLayout {
    val font = LoadedFont.load(FontSource.asset(context, "KotonTestSerif-Regular.otf"))
    return font.layOut(
        document = document,
        options = LayoutOptions(fontSize = 48f, lineHeight = 81.6f),
        frame =
            when (mode) {
                WritingMode.VerticalRl -> LayoutFrame.grid(mode, characters = 30, lines = 12)
                WritingMode.HorizontalTb -> LayoutFrame.grid(mode, characters = 20, lines = 18)
            }
    )
}

/** Draws a page of [layouts], whose pages are one after another, inside the padding. */
class PageView(context: Context, private val layouts: List<DocumentLayout>) : View(context) {
    private val painter = DocumentPainter(ink = Color.BLACK)
    val pageCount: Int = layouts.sumOf { it.pageCount }
    var page: Int = 0
        set(value) {
            field = value
            invalidate()
        }

    override fun onDraw(canvas: Canvas) {
        canvas.translate(paddingLeft.toFloat(), paddingTop.toFloat())
        var pageOfLayout = page
        for (layout in layouts) {
            painter.draw(canvas, layout, layout.linesOf(pageOfLayout))
            pageOfLayout -= layout.pageCount
        }
    }
}
