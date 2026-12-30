package me.yu7400ki.koton

import android.graphics.RectF
import java.nio.ByteBuffer
import java.nio.ByteOrder
import me.yu7400ki.koton.ffi.FfiGlyphOrientation
import me.yu7400ki.koton.ffi.FfiLayout
import me.yu7400ki.koton.ffi.FfiLists
import me.yu7400ki.koton.ffi.FfiRole

/** The glyphs and shapes of a layout in the form in which a canvas draws them. */
internal class Drawing(val runs: Array<GlyphRun>, val shapes: Array<Shape>) {
    companion object {
        fun of(layout: FfiLayout, lists: FfiLists, faces: List<FontFace>): Drawing {
            val lineCount = lists.lines.size
            return Drawing(
                runs =
                    Array(lists.runs.size) {
                        val run = lists.runs[it]
                        GlyphRun(
                            face = faces[run.fontIndex.toInt()],
                            size = run.size,
                            isAnnotation = run.role.isAnnotation,
                            isNoteMark = run.role == FfiRole.NOTE_MARK,
                            isSideways = run.orientation == FfiGlyphOrientation.SIDEWAYS,
                            glyphs =
                                layout.copyGlyphs(it, run.glyphCount.toInt(), lineCount).withoutThoseBeyondCanvas()
                        )
                    },
                shapes =
                    Array(lists.shapes.size) {
                        val shape = lists.shapes[it]
                        Shape(
                            isEllipse = shape.isEllipse,
                            isAnnotation = shape.role.isAnnotation,
                            isUnderline = shape.role == FfiRole.UNDERLINE,
                            line = shape.line.toInt(),
                            rect = shape.rect.toPublic()
                        )
                    }
            )
        }

        private val FfiRole.isAnnotation: Boolean
            get() =
                when (this) {
                    FfiRole.RUBY, FfiRole.EMPHASIS -> true
                    FfiRole.BODY, FfiRole.UNDERLINE, FfiRole.NOTE_MARK -> false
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

/** Glyphs that a canvas can draw at once. */
internal class GlyphRun(
    val face: FontFace,
    val size: Float,
    val isAnnotation: Boolean,
    val isNoteMark: Boolean,
    val isSideways: Boolean,
    val glyphs: Glyphs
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

/** A filled rectangle or ellipse, which is an underline or in place of a glyph. */
internal class Shape(
    val isEllipse: Boolean,
    val isAnnotation: Boolean,
    val isUnderline: Boolean,
    val line: Int,
    val rect: RectF
)
