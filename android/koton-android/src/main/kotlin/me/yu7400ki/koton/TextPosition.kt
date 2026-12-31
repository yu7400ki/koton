package me.yu7400ki.koton

import android.os.Parcel
import android.os.Parcelable

/**
 * A place between two characters. [offset] counts the UTF-16 units before the
 * position in the block, and is 0 in an image and a page break. A position
 * outside a document stands for the nearest position in it, and one inside a
 * character for the start of the character.
 *
 * The positions of the body are less than those of the notes, wherever the notes are placed.
 *
 * A `Bundle` and the `rememberSaveable` of Compose can hold a position.
 *
 * @param block the index of the block in the body or in the note.
 * @param note the index of the note that the block is in, or null in the body.
 */
class TextPosition(val block: Int, val offset: Int, val note: Int? = null) :
    Comparable<TextPosition>,
    Parcelable {
    override fun compareTo(other: TextPosition): Int =
        compareValuesBy(this, other, { it.note }, { it.block }, { it.offset })

    override fun equals(other: Any?): Boolean =
        other is TextPosition && other.note == note && other.block == block && other.offset == offset

    override fun hashCode(): Int = 31 * (31 * note.hashCode() + block) + offset

    override fun toString(): String =
        "TextPosition(block=$block, offset=$offset${if (note == null) "" else ", note=$note"})"

    override fun describeContents(): Int = 0

    override fun writeToParcel(dest: Parcel, flags: Int) {
        dest.writeInt(block)
        dest.writeInt(offset)
        dest.writeValue(note)
    }

    companion object {
        val Start: TextPosition = TextPosition(0, 0)

        @JvmField
        val CREATOR: Parcelable.Creator<TextPosition> =
            object : Parcelable.Creator<TextPosition> {
                override fun createFromParcel(source: Parcel): TextPosition =
                    TextPosition(source.readInt(), source.readInt(), source.readValue(null) as Int?)

                override fun newArray(size: Int): Array<TextPosition?> = arrayOfNulls(size)
            }
    }
}

/**
 * The text from one position to another. The order of the two arguments makes no difference. When only one of them is
 * in the body, or they are in two notes, the range is empty and at the lesser position.
 *
 * A `Bundle` and the `rememberSaveable` of Compose can hold a range.
 */
class PositionRange(a: TextPosition, b: TextPosition) : Parcelable {
    val start: TextPosition = minOf(a, b)
    val end: TextPosition = if (a.note == b.note) maxOf(a, b) else start
    val isEmpty: Boolean get() = start == end

    override fun equals(other: Any?): Boolean = other is PositionRange && other.start == start && other.end == end

    override fun hashCode(): Int = 31 * start.hashCode() + end.hashCode()

    override fun toString(): String = "PositionRange($start, $end)"

    override fun describeContents(): Int = 0

    override fun writeToParcel(dest: Parcel, flags: Int) {
        start.writeToParcel(dest, flags)
        end.writeToParcel(dest, flags)
    }

    companion object {
        @JvmField
        val CREATOR: Parcelable.Creator<PositionRange> =
            object : Parcelable.Creator<PositionRange> {
                override fun createFromParcel(source: Parcel): PositionRange = PositionRange(
                    TextPosition.CREATOR.createFromParcel(source),
                    TextPosition.CREATOR.createFromParcel(source)
                )

                override fun newArray(size: Int): Array<PositionRange?> = arrayOfNulls(size)
            }
    }
}
