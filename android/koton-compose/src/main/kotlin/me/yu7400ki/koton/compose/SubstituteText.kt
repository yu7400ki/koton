package me.yu7400ki.koton.compose

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.traversalIndex
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.roundToIntRect
import kotlin.math.ceil
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.Koton
import me.yu7400ki.koton.TextAlignment
import me.yu7400ki.koton.TextPosition

/**
 * Returns whether plain text stands in for a layout.
 *
 * It does in a preview, and in a test on the JVM without the native library, which [isAvailable] tells. On a device,
 * whose virtual machine is named Dalvik, a missing library is an error of the app.
 */
internal fun usesSubstitute(isPreview: Boolean, machine: String?, isAvailable: () -> Boolean): Boolean =
    isPreview || (machine != "Dalvik" && !isAvailable())

/** Whether this process has nothing to lay text out with, but can show plain text. */
internal val hasOnlySubstitute: Boolean by lazy {
    usesSubstitute(isPreview = false, System.getProperty("java.vm.name")) { Koton.isAvailable }
}

/** Returns the index of the block of the body with [position], or with the first mark of the note that it is in. */
internal fun Document.blockInBody(position: TextPosition): Int {
    val note = position.note ?: return position.block
    val block = blocks.indexOfFirst { it.paragraphs.any { text -> text.noteMarks.any { mark -> mark.note == note } } }
    return maxOf(block, 0)
}

/**
 * The blocks of [request] from [firstBlock] on as plain text in horizontal lines, in the area that a layout would
 * have. [modifier] is applied to that area.
 */
@Composable
internal fun SubstituteText(request: LayoutRequest, firstBlock: Int, look: TextLook, modifier: Modifier = Modifier) {
    val document = request.conditions.document
    val alone = request.conditions.alone
    val options = request.conditions.options
    val density = LocalDensity.current
    val style =
        with(density) {
            TextStyle(
                color = look.colors.text,
                fontSize = options.fontSize.toSp(),
                lineHeight = options.lineHeight.toSp()
            )
        }
    val blocks =
        remember(document, alone, firstBlock, request.size.height, options.lineHeight) {
            // Each paragraph takes a line at least.
            document.blocksOf(alone).drop(firstBlock).take(ceil(request.size.height / options.lineHeight).toInt() + 1)
        }
    val area = Rect(Offset(request.left, request.top), request.size).roundToIntRect()
    Column(
        Modifier.placedAt(area).then(modifier).clipToBounds().semantics {
            isTraversalGroup = true
            traversalIndex = -1f
        }
    ) {
        for (block in blocks) {
            when (block) {
                is Block.Paragraph -> {
                    val isHeading = block.heading?.end == block.text.length
                    BasicText(
                        remember(block) { block.textWithRuby() },
                        if (isHeading) Modifier.fillMaxWidth().semantics { heading() } else Modifier.fillMaxWidth(),
                        style.copy(textAlign = (block.format.alignment ?: options.alignment).toTextAlign())
                    )
                }

                is Block.Table ->
                    for (row in 0 until block.rowCount) {
                        Row(Modifier.fillMaxWidth()) {
                            for (column in 0 until block.columnCount) {
                                val cell = checkNotNull(block.cell(row, column))
                                val isHeading = row < block.headerRows || column < block.headerColumns
                                BasicText(
                                    remember(cell.paragraph) { cell.paragraph.textWithRuby() },
                                    if (isHeading) Modifier.weight(1f).semantics { heading() } else Modifier.weight(1f),
                                    style
                                )
                            }
                        }
                    }

                is Block.Image ->
                    Box(Modifier.aspectRatio(block.aspectRatio)) {
                        VisibleImage(block, block.description, look, order = 0f, Modifier)
                    }
            }
        }
    }
}

private fun Document.blocksOf(alone: Alone?): List<Block> = when (alone) {
    null -> blocks
    is Alone.Note -> blocksIn(alone.index).orEmpty()
    is Alone.Block -> listOfNotNull(blockAt(alone.start))
}

private fun TextAlignment.toTextAlign(): TextAlign = when (this) {
    TextAlignment.Justify -> TextAlign.Justify
    TextAlignment.Start -> TextAlign.Start
    TextAlignment.Center -> TextAlign.Center
    TextAlignment.End -> TextAlign.End
}

/** The text with each ruby in parentheses after the characters that it belongs to. */
private fun Block.Paragraph.textWithRuby(): String = buildString {
    for (run in runs) {
        val ruby = run.ruby
        when {
            ruby == null -> append(text, run.start, run.end)

            ruby.parts.isEmpty() -> append(text, run.start, run.end).append("（${ruby.text}）")

            else -> for (part in ruby.parts) {
                append(part.base)
                if (part.start < part.end) append("（").append(ruby.text, part.start, part.end).append("）")
            }
        }
    }
}

/** The width in relation to the height, which is that of a square while the size is unknown. */
private val Block.Image.aspectRatio: Float
    get() {
        val width = width ?: return 1f
        val height = height ?: return 1f
        return (width / height).takeIf { it.isFinite() && it > 0 } ?: 1f
    }
