package me.yu7400ki.koton.compose

import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.roundToIntRect
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.PositionRange

/** Text that screen readers read at once. Its characters are on the lines from [firstLine] on, within [bounds]. */
internal class SpokenPart(val text: String, val bounds: IntRect, val firstLine: Int)

/** Returns what screen readers read of the characters of this text: a part for each paragraph with a visible character. */
internal fun VisibleText.spokenParts(): List<SpokenPart> {
    val paragraphs = lines.groupBy {
        layout.lines[it].block
    }.filterKeys { layout.document.blocks[it] is Block.Paragraph }
    return paragraphs.values.mapNotNull { lines ->
        val range = PositionRange(layout.lines[lines.first()].range.start, layout.lines[lines.last()].range.end)
        // The last line of a paragraph ends where the next paragraph starts.
        val text = layout.document.text(range).removeSuffix("\n")
        val rects = lines.map { layout.lines[it].rect }
        val bounds =
            Rect(rects.minOf { it.left }, rects.minOf { it.top }, rects.maxOf { it.right }, rects.maxOf { it.bottom })
        if (text.isBlank()) null else SpokenPart(text, bounds.translate(origin).roundToIntRect(), lines.first())
    }
}
