package me.yu7400ki.koton

import android.graphics.RectF
import android.graphics.fonts.Font
import java.nio.ByteBuffer
import java.nio.ByteOrder
import me.yu7400ki.koton.ffi.FfiGlyphRun
import me.yu7400ki.koton.ffi.FfiLayout
import me.yu7400ki.koton.ffi.FfiOrientation
import me.yu7400ki.koton.ffi.FfiRole
import me.yu7400ki.koton.ffi.FfiTables

/** The glyphs and shapes of a layout in the form in which a canvas draws them. */
internal class Drawing(val runs: Array<GlyphRun>, val shapes: Array<Shape>) {
    companion object {
        fun of(layout: FfiLayout, tables: FfiTables, font: Font): Drawing {
            val lineCount = tables.lines.size
            return Drawing(
                runs = Array(tables.runs.size) { layout.copyRun(it, tables.runs[it], lineCount, font) },
                shapes =
                    Array(tables.shapes.size) {
                        val shape = tables.shapes[it]
                        Shape(shape.isEllipse, shape.role != FfiRole.BODY, shape.line.toInt(), shape.rect.toPublic())
                    }
            )
        }

        private fun FfiLayout.copyRun(index: Int, run: FfiGlyphRun, lineCount: Int, font: Font): GlyphRun {
            val count = run.glyphCount.toInt()
            val ids = allocate(count * Int.SIZE_BYTES)
            val positions = allocate(count * 2 * Float.SIZE_BYTES)
            val lineStarts = allocate((lineCount + 1) * Int.SIZE_BYTES)
            copyGlyphs(index.toUInt(), ids, positions, lineStarts)
            return GlyphRun(
                font = font,
                size = run.size,
                isAnnotation = run.role != FfiRole.BODY,
                isSideways = run.orientation == FfiOrientation.SIDEWAYS,
                startDistance = run.startDistance,
                ids = IntArray(count).also { ids.asIntBuffer().get(it) },
                positions = FloatArray(count * 2).also { positions.asFloatBuffer().get(it) },
                lineStarts = IntArray(lineCount + 1).also { lineStarts.asIntBuffer().get(it) }
            ).withoutGlyphsBeyondCanvas()
        }

        private fun allocate(size: Int): ByteBuffer = ByteBuffer.allocateDirect(size).order(ByteOrder.nativeOrder())
    }
}

/**
 * Glyphs that a canvas can draw at once.
 *
 * @param startDistance the distance from the start of a character along its line to the origin of its glyph.
 * @param positions the x and y of each origin. Those of sideways glyphs are on a canvas turned clockwise by 90 degrees.
 * @param lineStarts the first glyph of each line, and the number of glyphs at the end.
 */
internal class GlyphRun(
    val font: Font,
    val size: Float,
    val isAnnotation: Boolean,
    val isSideways: Boolean,
    val startDistance: Float,
    val ids: IntArray,
    val positions: FloatArray,
    val lineStarts: IntArray
) {
    /** Returns the run without the glyphs whose ids a canvas cannot tell from others, because it reads 16 bits of them. */
    fun withoutGlyphsBeyondCanvas(): GlyphRun {
        if (ids.all(::isDrawable)) {
            return this
        }
        val kept = ids.indices.filter { isDrawable(ids[it]) }
        // The number of the kept glyphs before each glyph.
        val keptBefore = IntArray(ids.size + 1)
        for (index in ids.indices) {
            keptBefore[index + 1] = keptBefore[index] + if (isDrawable(ids[index])) 1 else 0
        }
        return GlyphRun(
            font = font,
            size = size,
            isAnnotation = isAnnotation,
            isSideways = isSideways,
            startDistance = startDistance,
            ids = IntArray(kept.size) { ids[kept[it]] },
            positions = FloatArray(kept.size * 2) { positions[kept[it / 2] * 2 + it % 2] },
            lineStarts = IntArray(lineStarts.size) { keptBefore[lineStarts[it]] }
        )
    }

    private fun isDrawable(id: Int) = id ushr 16 == 0
}

/** A filled rectangle or ellipse in place of a glyph. */
internal class Shape(val isEllipse: Boolean, val isAnnotation: Boolean, val line: Int, val rect: RectF)
