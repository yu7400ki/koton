package me.yu7400ki.koton

/**
 * A place between two characters. [offset] counts the UTF-16 units before the
 * position in the block, and is 0 in an image and a page break. A position
 * outside a document stands for the nearest position in it, and one inside a
 * character for the start of the character.
 */
class TextPosition(val block: Int, val offset: Int) : Comparable<TextPosition> {
    override fun compareTo(other: TextPosition): Int = compareValuesBy(this, other, { it.block }, { it.offset })

    override fun equals(other: Any?): Boolean = other is TextPosition && other.block == block && other.offset == offset

    override fun hashCode(): Int = 31 * block + offset

    override fun toString(): String = "TextPosition(block=$block, offset=$offset)"

    companion object {
        val Start: TextPosition = TextPosition(0, 0)
    }
}

/** The text from one position to another. The order of the two arguments makes no difference. */
class PositionRange(a: TextPosition, b: TextPosition) {
    val start: TextPosition = minOf(a, b)
    val end: TextPosition = maxOf(a, b)
    val isEmpty: Boolean get() = start == end

    override fun equals(other: Any?): Boolean = other is PositionRange && other.start == start && other.end == end

    override fun hashCode(): Int = 31 * start.hashCode() + end.hashCode()

    override fun toString(): String = "PositionRange($start, $end)"
}
