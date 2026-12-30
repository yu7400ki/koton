package me.yu7400ki.koton

/**
 * A place between two characters. [offset] counts the UTF-16 units before the
 * position in the block, and is 0 in an image and a page break. A position
 * outside a document stands for the nearest position in it, and one inside a
 * character for the start of the character.
 *
 * The positions of the body are less than those of the notes, wherever the notes are placed.
 *
 * @param block the index of the block in the body or in the note.
 * @param note the index of the note that the block is in, or null in the body.
 */
class TextPosition(val block: Int, val offset: Int, val note: Int? = null) : Comparable<TextPosition> {
    override fun compareTo(other: TextPosition): Int =
        compareValuesBy(this, other, { it.note }, { it.block }, { it.offset })

    override fun equals(other: Any?): Boolean =
        other is TextPosition && other.note == note && other.block == block && other.offset == offset

    override fun hashCode(): Int = 31 * (31 * note.hashCode() + block) + offset

    override fun toString(): String =
        "TextPosition(block=$block, offset=$offset${if (note == null) "" else ", note=$note"})"

    companion object {
        val Start: TextPosition = TextPosition(0, 0)
    }
}

/**
 * The text from one position to another. The order of the two arguments makes no difference. When only one of them is
 * in the body, or they are in two notes, the range is empty and at the lesser position.
 */
class PositionRange(a: TextPosition, b: TextPosition) {
    val start: TextPosition = minOf(a, b)
    val end: TextPosition = if (a.note == b.note) maxOf(a, b) else start
    val isEmpty: Boolean get() = start == end

    override fun equals(other: Any?): Boolean = other is PositionRange && other.start == start && other.end == end

    override fun hashCode(): Int = 31 * start.hashCode() + end.hashCode()

    override fun toString(): String = "PositionRange($start, $end)"
}
