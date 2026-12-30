package me.yu7400ki.koton.compose

import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.roundToIntRect
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.PositionRange

/**
 * What screen readers read at once: the characters on the lines from [firstLine] on within [bounds], or a name for the
 * lack of them when it [isName].
 */
internal class SpokenPart(val text: String, val bounds: IntRect, val firstLine: Int, val isName: Boolean = false)

/** What screen readers read of a page or a screen: [parts], and the images under their names. */
internal class Reading(val parts: List<SpokenPart>, private val defaultImageName: String? = null) {
    fun nameOf(image: Block.Image): String? = image.description ?: defaultImageName
}

/**
 * Returns what screen readers read of the paragraphs [spoken] and of [images].
 *
 * A screen reader scrolls only from a part of the text. When there is no part to read, the images get a name, or [blank]
 * does, which starts at [firstLine].
 */
internal fun readingOf(
    spoken: List<SpokenPart>,
    images: List<ImagePlace>,
    look: TextLook,
    blank: IntRect?,
    firstLine: Int
): Reading {
    val names = look.names
    val canBeRead =
        spoken.isNotEmpty() || images.any { it.image.description != null || look.imageHasControls(it.image) }
    return when {
        canBeRead || names == null -> Reading(spoken)
        images.isNotEmpty() -> Reading(spoken, names.image)
        blank == null -> Reading(spoken)
        else -> Reading(listOf(SpokenPart(names.blankPage, blank, firstLine, isName = true)))
    }
}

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
