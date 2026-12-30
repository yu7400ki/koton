package me.yu7400ki.koton

import java.nio.ByteBuffer
import java.security.MessageDigest

/**
 * A text as a sequence of blocks. Two documents with equal blocks are equal.
 */
class Document(blocks: List<Block>) {
    val blocks: List<Block> = blocks.toList()

    /** The position after the last character of the last block. */
    val end: TextPosition
        get() = if (blocks.isEmpty()) TextPosition.Start else TextPosition(blocks.lastIndex, blocks.last().text.length)

    /**
     * A name of the content. In one version of koton, equal contents have the same one, and it can change in another
     * version. Documents that differ only in the sizes of images have the same one.
     */
    val contentKey: String by lazy { ContentDigest().apply { blocks.forEach(::add) }.toHex() }

    /** Returns the block that [position] is in, or null in a document without blocks. */
    fun blockAt(position: TextPosition): Block? = blocks.getOrNull(resolve(position).block)

    /** Returns the text of [range] without ruby. `\n` stands between two paragraphs. Images and page breaks have no text. */
    fun text(range: PositionRange): String {
        // The positions that the ends stand for can have another order.
        val resolved = PositionRange(resolve(range.start), resolve(range.end))
        val start = resolved.start
        val end = resolved.end
        return (start.block..end.block)
            .mapNotNull { index -> (blocks.getOrNull(index) as? Block.Paragraph)?.let { index to it.text } }
            .joinToString("\n") { (index, text) ->
                text.substring(
                    if (index == start.block) start.offset else 0,
                    if (index == end.block) end.offset else text.length
                )
            }
    }

    /** Returns the document with [width] and [height] as the size of each image named [key]. */
    fun withImageSize(key: String, width: Float, height: Float): Document = Document(
        blocks.map { if (it is Block.Image && it.key == key) Block.Image(key, width, height, it.description) else it }
    )

    /** Returns the position in the document that [position] stands for. */
    internal fun resolve(position: TextPosition): TextPosition {
        val text = (blocks.getOrNull(position.block) ?: return end).text
        val offset = position.offset.coerceIn(0, text.length)
        return TextPosition(position.block, if (text.hasCharacterAcross(offset)) offset - 1 else offset)
    }

    override fun equals(other: Any?): Boolean = other is Document && other.blocks == blocks

    override fun hashCode(): Int = blocks.hashCode()

    companion object {
        /**
         * Makes one paragraph of each line. Lines end at `\r\n`, `\n`, `\r`, or the end of [text].
         * An empty [text] makes no paragraph, and neither does a line end at the end of [text].
         */
        fun fromPlainText(text: String): Document = buildDocument {
            var start = 0
            while (start < text.length) {
                val end = text.indexOfAny(charArrayOf('\r', '\n'), start).let { if (it < 0) text.length else it }
                paragraph(text.substring(start, end))
                start = end + if (text.startsWith("\r\n", end)) 2 else 1
            }
        }
    }
}

private val Block.text: String get() = (this as? Block.Paragraph)?.text.orEmpty()

/** Returns whether [offset] is in a surrogate pair or between a carriage return and its line feed. */
private fun String.hasCharacterAcross(offset: Int): Boolean =
    hasSurrogatePairAcross(offset) || (offset in 1 until length && this[offset - 1] == '\r' && this[offset] == '\n')

private fun String.hasSurrogatePairAcross(offset: Int): Boolean =
    offset in 1 until length && this[offset - 1].isHighSurrogate() && this[offset].isLowSurrogate()

/** The hash of blocks. The length before each text and list keeps the hashes of different blocks apart. */
private class ContentDigest {
    private val digest = MessageDigest.getInstance("SHA-256")

    fun add(block: Block) {
        when (block) {
            is Block.Paragraph -> {
                add("paragraph")
                add(block.text)
                add(block.runs.size)
                block.runs.forEach(::add)
            }

            is Block.Image -> {
                add("image")
                add(block.key)
                add(block.description)
            }

            else -> {
                add("pageBreak")
            }
        }
    }

    private fun add(run: TextRun) {
        add(run.end)
        add(run.ruby?.text)
        add(run.emphasis?.name)
        add(run.orientation?.name)
    }

    private fun add(number: Int) = digest.update(ByteBuffer.allocate(Int.SIZE_BYTES).putInt(0, number))

    private fun add(text: String?) {
        add(text?.length ?: -1)
        // A surrogate without its counterpart has no form in UTF-8.
        val units = ByteBuffer.allocate(text.orEmpty().length * Char.SIZE_BYTES)
        units.asCharBuffer().put(text.orEmpty())
        digest.update(units)
    }

    fun toHex(): String = digest.digest().joinToString("") { "%02x".format(it) }
}

fun buildDocument(build: DocumentBuilder.() -> Unit): Document = DocumentBuilder().apply(build).build()

/** Keeps the functions of an outer builder out of the block of an inner one. */
@DslMarker
annotation class DocumentDsl

/** Each function that appends a block returns its index. */
@DocumentDsl
class DocumentBuilder internal constructor() {
    private val blocks = mutableListOf<Block>()

    fun paragraph(text: String): Int = paragraph { text(text) }

    fun paragraph(build: ParagraphBuilder.() -> Unit): Int = append(ParagraphBuilder().apply(build).build())

    /** Appends an image of [width] by [height] pixels, or of an unknown size when either is null. */
    fun image(key: String, width: Float? = null, height: Float? = null, description: String? = null): Int =
        append(Block.Image(key, width, height, description))

    /** Ends the page that has a line or an image. The next block starts a page. */
    fun pageBreak(): Int = append(Block.PageBreak())

    private fun append(block: Block): Int {
        blocks += block
        return blocks.lastIndex
    }

    internal fun build() = Document(blocks)
}

/**
 * A `\r\n`, `\n`, or `\r` in the text ends the line there. A surrogate pair in two calls is one character with the
 * decoration of the first call.
 */
@DocumentDsl
class ParagraphBuilder internal constructor() {
    private val text = StringBuilder()

    /** The runs cover [text] in order. Two runs without a decoration are never adjacent. */
    private val runs = mutableListOf<TextRun>()

    /** The values of the enclosing calls of [decorated]. */
    private var emphasis: EmphasisMark? = null
    private var orientation: TextOrientation? = null

    fun text(text: String) = append(text)

    /** Appends [base] with [ruby] beside it. An empty [ruby] is no ruby. */
    fun ruby(base: String, ruby: String) = append(base, ruby = if (ruby.isEmpty()) null else Ruby(ruby))

    /** Appends [base] with [mark] beside each character. */
    fun emphasis(base: String, mark: EmphasisMark = EmphasisMark.Standard) = append(base, emphasis = mark)

    /**
     * Appends what [build] appends, with the given decorations. A null keeps the decoration outside of [build].
     *
     * @param emphasis the mark beside each character. Ruby is between the characters and the marks.
     * @param orientation how letters, digits, and signs of half the width stand in vertical lines. Without one, it
     * depends on the word that they are in.
     */
    fun decorated(
        emphasis: EmphasisMark? = null,
        orientation: TextOrientation? = null,
        build: ParagraphBuilder.() -> Unit
    ) {
        val outerEmphasis = this.emphasis
        val outerOrientation = this.orientation
        this.emphasis = emphasis ?: outerEmphasis
        this.orientation = orientation ?: outerOrientation
        try {
            build(this)
        } finally {
            this.emphasis = outerEmphasis
            this.orientation = outerOrientation
        }
    }

    private fun append(base: String, ruby: Ruby? = null, emphasis: EmphasisMark? = this.emphasis) {
        val start = text.length
        text.append(base)
        val run = TextRun(start, text.length, ruby, emphasis, orientation)
        val last = runs.lastOrNull()
        when {
            run.isDecorated -> runs += run
            base.isEmpty() -> Unit
            last == null || last.isDecorated -> runs += run
            else -> runs[runs.lastIndex] = TextRun(last.start, run.end, null, null, null)
        }
    }

    internal fun build(): Block.Paragraph {
        val text = text.toString()
        val boundary = { offset: Int -> if (text.hasSurrogatePairAcross(offset)) offset + 1 else offset }
        val runs = runs.map { TextRun(boundary(it.start), boundary(it.end), it.ruby, it.emphasis, it.orientation) }
        return Block.Paragraph(text, runs.filter { it.isDecorated || it.start < it.end })
    }
}

abstract class Block internal constructor() {
    class Paragraph internal constructor(
        /** The text without ruby. */
        val text: String,
        val runs: List<TextRun>
    ) : Block() {
        override fun equals(other: Any?): Boolean = other is Paragraph && other.text == text && other.runs == runs

        override fun hashCode(): Int = 31 * text.hashCode() + runs.hashCode()
    }

    class Image internal constructor(
        /** The name by which the app finds the image again. */
        val key: String,
        /** The width in pixels, or null while it is unknown. */
        val width: Float?,
        /** The height in pixels, or null while it is unknown. */
        val height: Float?,
        /** What the image shows, which screen readers read out. */
        val description: String?
    ) : Block() {
        private val values get() = listOf(key, width, height, description)

        override fun equals(other: Any?): Boolean = other is Image && other.values == values

        override fun hashCode(): Int = values.hashCode()
    }

    class PageBreak internal constructor() : Block() {
        override fun equals(other: Any?): Boolean = other is PageBreak

        override fun hashCode(): Int = 0
    }
}

/** A part of a paragraph with one decoration, from [start] to [end] in UTF-16 units. */
class TextRun internal constructor(
    val start: Int,
    val end: Int,
    val ruby: Ruby?,
    val emphasis: EmphasisMark?,
    /** How letters, digits, and signs of half the width stand in vertical lines, or null when it depends on their word. */
    val orientation: TextOrientation?
) {
    internal val isDecorated: Boolean get() = ruby != null || emphasis != null || orientation != null

    private val values get() = listOf(start, end, ruby, emphasis, orientation)

    override fun equals(other: Any?): Boolean = other is TextRun && other.values == values

    override fun hashCode(): Int = values.hashCode()
}

/** The text beside the characters of a [TextRun]. */
class Ruby internal constructor(
    /** The whole text. */
    val text: String
) {
    override fun equals(other: Any?): Boolean = other is Ruby && other.text == text

    override fun hashCode(): Int = text.hashCode()
}

enum class EmphasisMark {
    /** The usual mark of the writing mode: `﹅` in vertical lines, and `•` in horizontal ones. */
    Standard
}

/** How letters, digits, and signs of half the width stand in a vertical line. */
enum class TextOrientation {
    /** Upright, one below another. */
    Upright,

    /** Turned clockwise by 90 degrees. */
    Sideways
}
