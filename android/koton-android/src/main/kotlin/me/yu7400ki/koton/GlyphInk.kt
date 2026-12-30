package me.yu7400ki.koton

import android.graphics.Paint
import android.graphics.RectF
import android.graphics.fonts.Font

/** Where the ink of the glyphs of [font] starts. Any thread can use it. */
internal class GlyphInk(private val font: Font) {
    // The bounds are whole pixels up to this size. Those of larger text are scaled from a small one.
    private val paint = Paint(Paint.SUBPIXEL_TEXT_FLAG).apply {
        textSize = 256f
        hinting = Paint.HINTING_OFF
    }
    private val bounds = RectF()

    /** The left and the top of each glyph in em, or NaN while they are not known. */
    private val pages = arrayOfNulls<FloatArray>(GLYPH_COUNT / GLYPHS_OF_PAGE)

    /** Makes room for the glyphs [ids], after which the other functions allocate nothing for them. */
    fun reserve(ids: IntArray) {
        // The lock is held for the known pages too, so that a layout that gets one sees its values. Those who draw see
        // them because they get the layout after it has reserved its glyphs.
        synchronized(this) {
            for (id in ids) {
                val page = id / GLYPHS_OF_PAGE
                if (pages[page] == null) {
                    pages[page] = FloatArray(GLYPHS_OF_PAGE * 2) { Float.NaN }
                }
            }
        }
    }

    /** Returns the distance in em from the origin of the reserved glyph [id] to the left of its ink. */
    fun leftOf(id: Int): Float = valueOf(id, 0)

    /** Returns the distance in em from the origin of the reserved glyph [id] down to the top of its ink. */
    fun topOf(id: Int): Float = valueOf(id, 1)

    private fun valueOf(id: Int, side: Int): Float {
        val page = checkNotNull(pages[id / GLYPHS_OF_PAGE])
        val index = id % GLYPHS_OF_PAGE * 2
        if (page[index + side].isNaN()) {
            measure(id, page, index)
        }
        return page[index + side]
    }

    @Synchronized
    private fun measure(id: Int, page: FloatArray, index: Int) {
        font.getGlyphBounds(id, paint, bounds)
        page[index] = bounds.left / paint.textSize
        page[index + 1] = bounds.top / paint.textSize
    }

    private companion object {
        /** A canvas reads 16 bits of the id of a glyph. */
        const val GLYPH_COUNT = 1 shl 16
        const val GLYPHS_OF_PAGE = 256
    }
}
