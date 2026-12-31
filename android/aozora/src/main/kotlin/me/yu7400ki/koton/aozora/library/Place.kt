package me.yu7400ki.koton.aozora.library

import kotlin.math.abs
import kotlin.math.roundToInt
import me.yu7400ki.koton.TextPosition

/**
 * What the blocks of a document depend on. A position of one version can be at other characters in another one.
 *
 * @property updated the day of the last change to the text, such as `2020-04-03`.
 * @property conversion the version of the conversion of the text to a document.
 */
data class TextVersion(val updated: String, val conversion: Int)

/**
 * A place in the body of a work, which can be found again in another version of the text.
 *
 * @property version the version that [position] is for.
 * @property quote the characters after the place.
 * @property fraction the part of the work before the place, from 0 to 1.
 */
data class Place(val position: TextPosition, val version: TextVersion, val quote: String, val fraction: Double)

/** The text of a version of a work, where [blocks] has the text of each block of the body, empty for an image. */
class BookText(val version: TextVersion, blocks: List<String>) {
    private val text = blocks.joinToString("")
    private val starts = blocks.runningFold(0) { start, block -> start + block.length }.dropLast(1)

    val length: Int get() = text.length

    fun placeAt(position: TextPosition): Place {
        val index = ((starts.getOrNull(position.block) ?: length) + position.offset).coerceAtMost(length)
        val quote = text.substring(index, minOf(index + QUOTE_LENGTH, length))
        // The database cannot keep a half of a character.
        val isCut = quote.lastOrNull()?.isHighSurrogate() == true
        return Place(
            position,
            version,
            if (isCut) quote.dropLast(1) else quote,
            if (length == 0) 0.0 else index.toDouble() / length
        )
    }

    /**
     * Returns [place] with its position in this version, which is that of its quote. The nearest one to the fraction
     * counts when the quote is there more than once, and the fraction itself when it is not there. The quote and the
     * fraction stay, so that a later version with the quote still leads to the first place.
     */
    fun find(place: Place): Place {
        if (place.version == version) return place
        val expected = (place.fraction * length).roundToInt()
        val index =
            listOf(text.lastIndexOf(place.quote, expected), text.indexOf(place.quote, expected))
                .filter { it >= 0 && place.quote.isNotEmpty() }
                .minByOrNull { abs(it - expected) }
        return place.copy(position = positionAt(index ?: expected), version = version)
    }

    private fun positionAt(index: Int): TextPosition {
        // The last of the blocks with one start is the one with the character.
        val block = starts.indexOfLast { it <= index }.coerceAtLeast(0)
        return TextPosition(block, index - (starts.getOrNull(block) ?: 0))
    }

    private companion object {
        const val QUOTE_LENGTH = 32
    }
}
