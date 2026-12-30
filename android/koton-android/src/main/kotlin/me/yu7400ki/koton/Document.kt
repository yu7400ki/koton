package me.yu7400ki.koton

import java.nio.ByteBuffer
import java.security.MessageDigest

/**
 * A text as a sequence of blocks. Two documents with equal blocks are equal.
 */
class Document(blocks: List<Block>) {
    /** The blocks of the text. */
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

/** The hash of blocks. A mark of the type before each value keeps the hashes of different blocks apart. */
private class ContentDigest {
    private val digest = MessageDigest.getInstance("SHA-256")

    fun add(block: Block) {
        when (block) {
            is Block.Paragraph -> addAll("paragraph", *block.values.toTypedArray())
            is Block.Image -> addAll("image", block.key, block.description)
            else -> addAll("pageBreak")
        }
    }

    private fun addAll(vararg values: Any?) = values.forEach(::add)

    private fun add(value: Any?) {
        when (value) {
            null -> add('0', 0)

            is Int -> add('i', value)

            is Float -> add('f', value.toBits())

            is Enum<*> -> add(value.name)

            is String -> add(value)

            is List<*> -> {
                add('l', value.size)
                value.forEach(::add)
            }

            is ParagraphFormat -> add(value.values)

            is Heading -> add(value.values)

            is TextRun -> add(value.values)

            is Ruby -> add(value.values)

            is RubyPart -> add(value.values)

            else -> error("no hash of $value")
        }
    }

    private fun add(text: String) {
        add('s', text.length)
        // A surrogate without its counterpart has no form in UTF-8.
        val units = ByteBuffer.allocate(text.length * Char.SIZE_BYTES)
        units.asCharBuffer().put(text)
        digest.update(units)
    }

    private fun add(type: Char, number: Int) =
        digest.update(ByteBuffer.allocate(Char.SIZE_BYTES + Int.SIZE_BYTES).putChar(0, type).putInt(2, number))

    fun toHex(): String = digest.digest().joinToString("") { "%02x".format(it) }
}

fun buildDocument(build: DocumentBuilder.() -> Unit): Document = DocumentBuilder().apply(build).build()

/** Keeps the functions of an outer builder out of the block of an inner one. */
@DslMarker
annotation class DocumentDsl

/** Each function appends a block and returns its index. */
@DocumentDsl
abstract class BlocksBuilder internal constructor() {
    internal val blocks = mutableListOf<Block>()

    fun paragraph(text: String, format: ParagraphFormat = ParagraphFormat.Default): Int =
        paragraph(format) { text(text) }

    fun paragraph(format: ParagraphFormat = ParagraphFormat.Default, build: ParagraphBuilder.() -> Unit): Int =
        append(ParagraphBuilder().apply(build).build(format))

    /**
     * Appends a heading of [level]. The highest level is 1, and 0 stands for it. The lines of a heading
     * share a page with the text or the image that follows, when they fit.
     */
    fun heading(level: Int, text: String, format: ParagraphFormat = ParagraphFormat.Default): Int =
        heading(level, format) { text(text) }

    fun heading(
        level: Int,
        format: ParagraphFormat = ParagraphFormat.Default,
        build: ParagraphBuilder.() -> Unit
    ): Int = append(
        ParagraphBuilder().run {
            build()
            runInHeading(level)
            build(format)
        }
    )

    /** Appends the caption of the image at [target]. Without one there, it is set like a paragraph. */
    fun caption(target: Caption, text: String, format: ParagraphFormat = ParagraphFormat.Default): Int =
        caption(target, format) { text(text) }

    fun caption(
        target: Caption,
        format: ParagraphFormat = ParagraphFormat.Default,
        build: ParagraphBuilder.() -> Unit
    ): Int = append(ParagraphBuilder().apply(build).build(format, target))

    /** Appends an image of [width] by [height] pixels, or of an unknown size when either is null. */
    fun image(key: String, width: Float? = null, height: Float? = null, description: String? = null): Int =
        append(Block.Image(key, width, height, description))

    /** Ends the page that has a line or an image. The next block starts a page. */
    fun pageBreak(): Int = append(Block.PageBreak())

    private fun append(block: Block): Int {
        blocks += block
        return blocks.lastIndex
    }
}

class DocumentBuilder internal constructor() : BlocksBuilder() {
    internal fun build() = Document(blocks)
}

/**
 * A `\r\n`, `\n`, or `\r` in the text ends the line there. A surrogate pair in two calls is one character with the
 * decoration of the first call.
 */
@DocumentDsl
class ParagraphBuilder internal constructor() {
    private val text = StringBuilder()

    /** The runs cover [text] in order. Two runs without a decoration are adjacent only at the end of [heading]. */
    private val runs = mutableListOf<TextRun>()

    /** The values of the enclosing calls of [decorated]. */
    private var decoration = Decoration.None

    private var heading: Heading? = null

    fun text(text: String) = append(text, decoration)

    /** Appends [base] with [ruby] beside it. An empty [ruby] is no ruby. */
    fun ruby(base: String, ruby: String) = append(base, decoration.copy(ruby = Ruby.of(listOf("" to ruby))))

    /**
     * Appends a word with a ruby beside each of its parts. A part is a base and its ruby. A line can end between two
     * parts, and each ruby stays with its base.
     */
    fun ruby(vararg parts: Pair<String, String>) =
        append(parts.joinToString("") { it.first }, decoration.copy(ruby = Ruby.of(parts.asList())))

    /** Appends [base] with [mark] beside each character. */
    fun emphasis(base: String, mark: Emphasis = Emphasis.Standard) = append(base, decoration.copy(emphasis = mark))

    /**
     * Appends what [build] appends, with the given decorations. A null keeps the decoration outside of [build].
     *
     * @param font the name of the fonts in [FontSet.named].
     * @param scale the font size as a multiple of that of the paragraph.
     * @param emphasis the mark beside each character. Ruby is between the characters and the marks.
     * @param underline the line along the characters.
     * @param orientation how letters, digits, and signs of half the width stand in vertical lines. Without one, it
     * depends on the word that they are in.
     */
    fun decorated(
        font: String? = null,
        scale: Float? = null,
        emphasis: Emphasis? = null,
        underline: Underline? = null,
        orientation: TextOrientation? = null,
        build: ParagraphBuilder.() -> Unit
    ) {
        val outer = decoration
        decoration =
            outer.copy(
                font = font ?: outer.font,
                scale = scale ?: outer.scale,
                emphasis = emphasis ?: outer.emphasis,
                underline = underline ?: outer.underline,
                orientation = orientation ?: outer.orientation
            )
        try {
            build(this)
        } finally {
            decoration = outer
        }
    }

    /**
     * Makes the text that the paragraph has so far a heading of [level]. The text that is appended later follows it on
     * the same line.
     */
    fun runInHeading(level: Int) {
        heading = Heading(if (level == 0) 1 else level, 0, text.length)
    }

    private fun append(base: String, decoration: Decoration) {
        val start = text.length
        text.append(base)
        val run = TextRun(start, text.length, decoration)
        val last = runs.lastOrNull()
        when {
            run.isDecorated -> runs += run
            base.isEmpty() -> Unit
            last == null || last.isDecorated || heading?.end == start -> runs += run
            else -> runs[runs.lastIndex] = TextRun(last.start, run.end, decoration)
        }
    }

    internal fun build(format: ParagraphFormat, caption: Caption? = null): Block.Paragraph {
        val text = text.toString()
        val boundary = { offset: Int -> if (text.hasSurrogatePairAcross(offset)) offset + 1 else offset }
        val runs =
            runs.map { run ->
                val ruby = run.ruby?.withBasesOf(text, run.start, boundary)
                TextRun(boundary(run.start), boundary(run.end), run.decoration.copy(ruby = ruby))
            }
        val heading = heading?.takeIf { caption == null }?.let { Heading(it.level, it.start, boundary(it.end)) }
        return Block.Paragraph(text, runs.filter { it.isDecorated || it.start < it.end }, heading, caption, format)
    }
}

/**
 * The font size of a paragraph, and where its lines stand. By default, they are those of the body: the lines fill their
 * length, and no space is around the paragraph. Two formats with equal values are equal.
 *
 * @param font the name of the fonts in [FontSet.named]. With null, they are those without a name.
 * @param scale the font size as a multiple of that of the body.
 * @param lineHeightRatio the distance between the starts of two lines as a multiple of the font size of the paragraph.
 * With null, it is that of the body for a [scale] of 1 without a [lineSpan], and leaves half of the font size between
 * the characters of two lines for others.
 * @param lineSpan the number of lines of the body that the paragraph takes the place of. It stands in the middle of
 * them, and takes more when it does not fit or has several lines. 0 stands for 1. With null, its lines follow those
 * before it.
 * @param indent the space before the start of every line as a multiple of the font size of the body.
 * @param endIndent the space after the end of every line as a multiple of the font size of the body.
 * @param firstIndent the space before the start of the first line, after that of [indent], as a multiple of the font
 * size of the paragraph.
 * @param restIndent the space before the start of every line but the first, after that of [indent], as a multiple of
 * the font size of the paragraph.
 * @param alignment where the lines end. With null, it is where the options of the layout say.
 * @param linesBefore the number of lines of the body that are left empty before the paragraph.
 * @param linesAfter the number of lines of the body that are left empty after the paragraph. None of them starts a page.
 */
class ParagraphFormat(
    val font: String? = null,
    val scale: Float = 1f,
    val lineHeightRatio: Float? = null,
    val lineSpan: Int? = null,
    val indent: Float = 0f,
    val endIndent: Float = 0f,
    val firstIndent: Float = 0f,
    val restIndent: Float = 0f,
    val alignment: TextAlignment? = null,
    val linesBefore: Int = 0,
    val linesAfter: Int = 0
) {
    internal val values
        get() =
            listOf(
                font,
                scale,
                lineHeightRatio,
                lineSpan,
                indent,
                endIndent,
                firstIndent,
                restIndent,
                alignment,
                linesBefore,
                linesAfter
            )

    override fun equals(other: Any?): Boolean = other is ParagraphFormat && other.values == values

    override fun hashCode(): Int = values.hashCode()

    companion object {
        val Default: ParagraphFormat = ParagraphFormat()
    }
}

abstract class Block internal constructor() {
    /** Text that starts on a line of its own. */
    class Paragraph internal constructor(
        /** The text without ruby. */
        val text: String,
        val runs: List<TextRun>,
        /** The heading as it was given, whose title can be empty. */
        internal val givenHeading: Heading?,
        /** Which block the paragraph is the caption of. */
        val caption: Caption?,
        val format: ParagraphFormat
    ) : Block() {
        /** The heading that the paragraph is or starts with. */
        val heading: Heading? get() = givenHeading?.takeIf { it.start < it.end }

        internal val values get() = listOf(text, runs, givenHeading, caption, format)

        override fun equals(other: Any?): Boolean = other is Paragraph && other.values == values

        override fun hashCode(): Int = values.hashCode()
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

/** The title of a part of a document, from [start] to [end] in UTF-16 units of the paragraph. */
class Heading internal constructor(
    /** The place in the structure of the document: 1 for the highest level, and more for the parts of a part. */
    val level: Int,
    val start: Int,
    val end: Int
) {
    internal val values get() = listOf(level, start, end)

    override fun equals(other: Any?): Boolean = other is Heading && other.values == values

    override fun hashCode(): Int = values.hashCode()
}

/** The image that a paragraph is the caption of. The two share a page when they fit. */
enum class Caption {
    /** The block before the paragraph. Only other captions of it may stand between the two. */
    OfPrevious,

    /** The block after the paragraph. Only other captions of it may stand between the two. */
    OfNext
}

/** A part of a paragraph with one decoration, from [start] to [end] in UTF-16 units. */
class TextRun internal constructor(val start: Int, val end: Int, internal val decoration: Decoration) {
    /** The name of the fonts in [FontSet.named], or null for those of the paragraph. */
    val font: String? get() = decoration.font

    /** The font size as a multiple of that of the paragraph. */
    val scale: Float get() = decoration.scale
    val ruby: Ruby? get() = decoration.ruby
    val emphasis: Emphasis? get() = decoration.emphasis
    val underline: Underline? get() = decoration.underline

    /** How letters, digits, and signs of half the width stand in vertical lines, or null when it depends on their word. */
    val orientation: TextOrientation? get() = decoration.orientation

    internal val isDecorated: Boolean get() = decoration != Decoration.None

    internal val values get() = listOf(start, end, font, scale, ruby, emphasis, underline, orientation)

    override fun equals(other: Any?): Boolean = other is TextRun && other.values == values

    override fun hashCode(): Int = values.hashCode()
}

/** How the characters of a [TextRun] are set, and what stands beside them. */
internal data class Decoration(
    val font: String? = null,
    val scale: Float = 1f,
    val ruby: Ruby? = null,
    val emphasis: Emphasis? = null,
    val underline: Underline? = null,
    val orientation: TextOrientation? = null
) {
    companion object {
        val None = Decoration()
    }
}

/** The text beside the characters of a [TextRun]. */
class Ruby private constructor(
    /** The whole text. */
    val text: String,
    /** The parts of a word with the ruby of each. A ruby beside all characters of the run together has none. */
    val parts: List<RubyPart>
) {
    internal val values get() = listOf(text, parts)

    /** The base and the ruby of each part. The base of a ruby beside all characters of the run is empty. */
    internal val pairs: List<Pair<String, String>>
        get() = parts.map { it.base to text.substring(it.start, it.end) }.ifEmpty { listOf("" to text) }

    /**
     * Returns the ruby with the bases that its parts have in [text], where the first one starts at [start]. [boundary]
     * returns where a character starts that begins before an offset.
     */
    internal fun withBasesOf(text: String, start: Int, boundary: (Int) -> Int): Ruby? {
        if (parts.isEmpty()) {
            return this
        }
        var end = start
        return of(
            pairs.map { (base, ruby) ->
                val partStart = end
                end += base.length
                text.substring(boundary(partStart), boundary(end)) to ruby
            }
        )
    }

    override fun equals(other: Any?): Boolean = other is Ruby && other.values == values

    override fun hashCode(): Int = values.hashCode()

    override fun toString(): String = pairs.joinToString("") { (base, ruby) -> "$base($ruby)" }

    internal companion object {
        /**
         * Returns the ruby of [parts], each of which is a base and its ruby, or null when no part has a ruby. The ruby
         * of a part without a base belongs to the part before it, or to the first one with a base.
         */
        fun of(parts: List<Pair<String, String>>): Ruby? {
            val text = parts.joinToString("") { it.second }
            val withBase = mutableListOf<RubyPart>()
            var end = 0
            for ((base, ruby) in parts) {
                val start = if (withBase.isEmpty()) 0 else end
                end += ruby.length
                if (base.isNotEmpty()) {
                    withBase += RubyPart(base, start, end)
                } else if (withBase.isNotEmpty()) {
                    val last = withBase.removeAt(withBase.lastIndex)
                    withBase += RubyPart(last.base, last.start, end)
                }
            }
            return if (text.isEmpty()) null else Ruby(text, if (withBase.size > 1) withBase else emptyList())
        }
    }
}

/** A part of a word and the ruby beside it, from [start] to [end] in UTF-16 units of [Ruby.text]. */
class RubyPart internal constructor(
    /** The characters that the ruby belongs to. */
    val base: String,
    val start: Int,
    val end: Int
) {
    internal val values get() = listOf(base, start, end)

    override fun equals(other: Any?): Boolean = other is RubyPart && other.values == values

    override fun hashCode(): Int = values.hashCode()
}

/** A mark that emphasizes a character. */
enum class Emphasis {
    /** The usual mark of the writing mode: `﹅` in vertical lines, and `•` in horizontal ones. */
    Standard,

    /** `﹅`, U+FE45. */
    Sesame,

    /** `﹆`, U+FE46. */
    WhiteSesame,

    /** `•`, U+2022. */
    Bullet,

    /** `◦`, U+25E6. */
    WhiteBullet,

    /** `●`, U+25CF. */
    BlackCircle,

    /** `○`, U+25CB. */
    WhiteCircle,

    /** `◎`, U+25CE. */
    Bullseye,

    /** `◉`, U+25C9. */
    Fisheye,

    /** `▲`, U+25B2. */
    BlackTriangle,

    /** `△`, U+25B3. */
    WhiteTriangle
}

/** A line along the characters: at the right of vertical ones, and below horizontal ones. */
enum class Underline {
    /** One line without gaps. */
    Solid
}

/** How letters, digits, and signs of half the width stand in a vertical line. */
enum class TextOrientation {
    /** Upright, one below another. */
    Upright,

    /** Turned clockwise by 90 degrees. */
    Sideways
}
