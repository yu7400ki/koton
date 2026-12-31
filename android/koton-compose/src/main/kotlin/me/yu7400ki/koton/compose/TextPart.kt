package me.yu7400ki.koton.compose

import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TableCell
import me.yu7400ki.koton.TextPosition

/** A paragraph of its own, or that of a [cell] of a table. Its characters are those of [range] in the document. */
internal class TextPart(val paragraph: Block.Paragraph, start: TextPosition, val cell: TableCell? = null) {
    val range: PositionRange =
        start.run { PositionRange(this, TextPosition(block, offset + paragraph.text.length, note)) }
}

/** Returns the part that has [position], or null in an image, a page break, or a table without cells. */
internal fun Document.partAt(position: TextPosition): TextPart? = when (val block = blockAt(position)) {
    is Block.Paragraph -> TextPart(block, position.run { TextPosition(this.block, 0, note) })

    is Block.Table ->
        block.cellAt(position.offset)?.let {
            TextPart(it.paragraph, TextPosition(position.block, it.start, position.note), it)
        }

    else -> null
}

/** Returns the paragraphs of this block, which are those of the cells in a table. */
internal val Block.paragraphs: List<Block.Paragraph>
    get() = when (this) {
        is Block.Paragraph -> listOf(this)

        is Block.Table ->
            (0 until rowCount).flatMap { row ->
                (0 until columnCount).mapNotNull { cell(row, it)?.paragraph }
            }

        else -> emptyList()
    }

/** Returns the part that has the characters of [line], or null for an image. */
internal fun DocumentLayout.partOf(line: Int): TextPart? = document.partAt(lines[line].range.start)
