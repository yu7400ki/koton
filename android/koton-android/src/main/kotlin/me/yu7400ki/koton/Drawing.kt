package me.yu7400ki.koton

import android.graphics.Paint
import android.graphics.RectF
import android.graphics.fonts.Font
import android.util.SparseArray
import java.nio.ByteBuffer
import java.nio.ByteOrder
import me.yu7400ki.koton.ffi.FfiLayout
import me.yu7400ki.koton.ffi.FfiOrientation
import me.yu7400ki.koton.ffi.FfiRole
import me.yu7400ki.koton.ffi.FfiTables

/** The glyphs and shapes of a layout in the form in which a canvas draws them. */
internal class Drawing(val runs: Array<GlyphRun>, val shapes: Array<Shape>) {
    companion object {
        fun of(layout: FfiLayout, tables: FfiTables, mode: WritingMode, font: Font): Drawing {
            val lineCount = tables.lines.size
            val bounds = GlyphBounds(font)
            return Drawing(
                runs =
                    Array(tables.runs.size) {
                        val run = tables.runs[it]
                        val glyphs = layout.copyGlyphs(it, run.glyphCount.toInt(), lineCount).withoutThoseBeyondCanvas()
                        val isSideways = run.orientation == FfiOrientation.SIDEWAYS
                        val isAlongY = mode == WritingMode.VerticalRl && !isSideways
                        GlyphRun(
                            font = font,
                            size = run.size,
                            isAnnotation = run.role != FfiRole.BODY,
                            isSideways = isSideways,
                            glyphs = glyphs,
                            inkStarts = bounds.inkStartsOf(glyphs, run.size, isAlongY)
                        )
                    },
                shapes =
                    Array(tables.shapes.size) {
                        val shape = tables.shapes[it]
                        Shape(shape.isEllipse, shape.role != FfiRole.BODY, shape.line.toInt(), shape.rect.toPublic())
                    }
            )
        }

        private fun FfiLayout.copyGlyphs(run: Int, count: Int, lineCount: Int): Glyphs {
            val ids = allocate(count * Int.SIZE_BYTES)
            val positions = allocate(count * 2 * Float.SIZE_BYTES)
            val lineStarts = allocate((lineCount + 1) * Int.SIZE_BYTES)
            copyGlyphs(run.toUInt(), ids, positions, lineStarts)
            return Glyphs(
                ids = IntArray(count).also { ids.asIntBuffer().get(it) },
                positions = FloatArray(count * 2).also { positions.asFloatBuffer().get(it) },
                lineStarts = IntArray(lineCount + 1).also { lineStarts.asIntBuffer().get(it) }
            )
        }

        private fun allocate(size: Int): ByteBuffer = ByteBuffer.allocateDirect(size).order(ByteOrder.nativeOrder())
    }
}

/**
 * Glyphs that a canvas can draw at once.
 *
 * @param inkStarts where the ink of each glyph starts along its line.
 */
internal class GlyphRun(
    val font: Font,
    val size: Float,
    val isAnnotation: Boolean,
    val isSideways: Boolean,
    val glyphs: Glyphs,
    val inkStarts: FloatArray
)

/**
 * @param positions the x and y of each origin. Those of sideways glyphs are on a canvas turned clockwise by 90 degrees.
 * @param lineStarts the first glyph of each line, and the number of glyphs at the end.
 */
internal class Glyphs(val ids: IntArray, val positions: FloatArray, val lineStarts: IntArray) {
    /** Returns the glyphs without those whose ids a canvas cannot tell from others, because it reads 16 bits of them. */
    fun withoutThoseBeyondCanvas(): Glyphs {
        if (ids.all(::isDrawable)) {
            return this
        }
        val kept = ids.indices.filter { isDrawable(ids[it]) }
        // The number of the kept glyphs before each glyph.
        val keptBefore = IntArray(ids.size + 1)
        for (index in ids.indices) {
            keptBefore[index + 1] = keptBefore[index] + if (isDrawable(ids[index])) 1 else 0
        }
        return Glyphs(
            ids = IntArray(kept.size) { ids[kept[it]] },
            positions = FloatArray(kept.size * 2) { positions[kept[it / 2] * 2 + it % 2] },
            lineStarts = IntArray(lineStarts.size) { keptBefore[lineStarts[it]] }
        )
    }

    private fun isDrawable(id: Int) = id ushr 16 == 0
}

/** The bounds of the ink of the glyphs of [font]. */
private class GlyphBounds(private val font: Font) {
    // The bounds are whole pixels up to this size. Those of larger text are scaled from a small one.
    private val paint = Paint(Paint.SUBPIXEL_TEXT_FLAG).apply {
        textSize = 256f
        hinting = Paint.HINTING_OFF
    }
    private val known = SparseArray<RectF>()

    /** Returns where the ink of each of [glyphs] starts at [size]: its top when [isAlongY], and its left otherwise. */
    fun inkStartsOf(glyphs: Glyphs, size: Float, isAlongY: Boolean): FloatArray = FloatArray(glyphs.ids.size) {
        val bounds = of(glyphs.ids[it])
        val start = if (isAlongY) bounds.top else bounds.left
        glyphs.positions[it * 2 + if (isAlongY) 1 else 0] + start * size / paint.textSize
    }

    private fun of(id: Int): RectF = known[id] ?: RectF().also {
        font.getGlyphBounds(id, paint, it)
        known.put(id, it)
    }
}

/** A filled rectangle or ellipse in place of a glyph. */
internal class Shape(val isEllipse: Boolean, val isAnnotation: Boolean, val line: Int, val rect: RectF)
