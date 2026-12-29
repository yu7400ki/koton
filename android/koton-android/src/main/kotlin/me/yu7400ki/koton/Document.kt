package me.yu7400ki.koton

/**
 * A text as a sequence of blocks. Two documents with equal blocks are equal.
 */
class Document(blocks: List<Block>) {
    val blocks: List<Block> = blocks.toList()

    override fun equals(other: Any?): Boolean = other is Document && other.blocks == blocks

    override fun hashCode(): Int = blocks.hashCode()
}

fun buildDocument(build: DocumentBuilder.() -> Unit): Document = DocumentBuilder().apply(build).build()

/** Each function that appends a block returns its index. */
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

/** A `\r\n`, `\n`, or `\r` in the text ends the line there. */
class ParagraphBuilder internal constructor() {
    private val text = StringBuilder()
    private val runs = mutableListOf<TextRun>()

    fun text(text: String) = append(text, null, null)

    /** Appends [base] with [ruby] beside it. An empty [ruby] is no ruby. */
    fun ruby(base: String, ruby: String) = append(base, ruby, null)

    /** Appends [base] with [mark] beside each character, and with [ruby] outside the marks. */
    fun emphasis(base: String, mark: EmphasisMark = EmphasisMark.Sesame, ruby: String? = null) =
        append(base, ruby, mark)

    private fun append(base: String, ruby: String?, mark: EmphasisMark?) {
        if (base.isNotEmpty()) {
            val start = text.length
            text.append(base)
            runs += TextRun(start, text.length, ruby?.takeIf { it.isNotEmpty() }, mark)
        }
    }

    internal fun build() = Block.Paragraph(text.toString(), runs.toList())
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
class TextRun internal constructor(val start: Int, val end: Int, val ruby: String?, val emphasis: EmphasisMark?) {
    private val values get() = listOf(start, end, ruby, emphasis)

    override fun equals(other: Any?): Boolean = other is TextRun && other.values == values

    override fun hashCode(): Int = values.hashCode()
}

enum class EmphasisMark {
    /** `丶` beside each character. */
    Sesame
}
