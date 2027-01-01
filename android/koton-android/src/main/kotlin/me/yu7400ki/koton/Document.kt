package me.yu7400ki.koton

import java.nio.ByteBuffer
import java.security.MessageDigest

/**
 * A text as a sequence of blocks. Two documents with equal blocks and notes are equal.
 *
 * @param notes the texts that marks in the body or in other notes refer to.
 */
class Document(blocks: List<Block>, notes: List<Note> = emptyList()) {
    /** The blocks of the body. */
    val blocks: List<Block> = blocks.toList()
    val notes: List<Note> = notes.toList()

    /** The position after the last character of the last block of the body. */
    val end: TextPosition get() = endOf(null)

    /**
     * A name of the content. In one version of koton, equal contents have the same one, and it can change in another
     * version. Documents that differ only in the sizes of images and in the formats of paragraphs have the same one.
     */
    val contentKey: String by lazy { ContentDigest().apply { addAll(blocks, notes) }.toHex() }

    /** Returns the block that [position] is in, or null when the body or the note has no blocks. */
    fun blockAt(position: TextPosition): Block? = resolve(position).let { blocksOf(it.note).getOrNull(it.block) }

    /**
     * Returns the text of [range] without ruby and the marks of notes. `\n` stands between two paragraphs. Blocks that
     * are images and page breaks have no text.
     */
    fun text(range: PositionRange): String =
        joinText(range) { block, start, end -> block.text.orEmpty().substring(start, end) }

    /**
     * Returns the text of [range] in the form that spreadsheets paste. It is that of [text], and where the range has
     * more than one cell of a table, a cell with `\t`, `\n`, `\r`, or `"` stands in `"`, with each `"` in it doubled.
     */
    fun textForCopy(range: PositionRange): String = joinText(range) { block, start, end ->
        if (block is Block.Table) block.textForCopy(start, end) else block.text.orEmpty().substring(start, end)
    }

    /** Joins what [textOf] returns for the part of each block with a text in [range]. */
    private fun joinText(range: PositionRange, textOf: (Block, start: Int, end: Int) -> String): String {
        // The positions that the ends stand for can have another order.
        val resolved = PositionRange(resolve(range.start), resolve(range.end))
        val start = resolved.start
        val end = resolved.end
        val blocks = blocksOf(start.note)
        return (start.block..end.block)
            .mapNotNull { index ->
                val block = blocks.getOrNull(index)
                block?.text?.let { text ->
                    textOf(
                        block,
                        if (index == start.block) start.offset else 0,
                        if (index == end.block) end.offset else text.length
                    )
                }
            }.joinToString("\n")
    }

    /** Returns the document with [width] and [height] as the size of each image named [key]. */
    fun withImageSize(key: String, width: Float, height: Float): Document {
        val resize = { image: Block.Image ->
            if (image.key == key) Block.Image(key, width, height, image.description, image.spansColumns) else image
        }
        return Document(
            blocks.map { it.withImages(resize) },
            notes.map { note -> Note(note.blocks.map { it.withImages(resize) }) }
        )
    }

    /** Returns the blocks of the body, or those of [note]. A note that the document lacks has none. */
    internal fun blocksOf(note: Int?): List<Block> =
        if (note == null) blocks else notes.getOrNull(note)?.blocks.orEmpty()

    /** Returns the position after the last character of the body or of [note]. */
    internal fun endOf(note: Int?): TextPosition {
        val blocks = blocksOf(note)
        return TextPosition(blocks.lastIndex.coerceAtLeast(0), blocks.lastOrNull()?.text.orEmpty().length, note)
    }

    /** Returns the position in the document that [position] stands for. */
    internal fun resolve(position: TextPosition): TextPosition {
        val note = position.note
        if (note != null && note !in notes.indices) {
            return end
        }
        val block = blocksOf(note).getOrNull(position.block) ?: return endOf(note)
        val offset =
            when (block) {
                is Block.Paragraph -> block.startOfCharacterAt(position.offset)

                is Block.Table ->
                    block.cellAt(position.offset)?.run {
                        start + paragraph.startOfCharacterAt(position.offset - start)
                    } ?: 0

                else -> 0
            }
        return TextPosition(position.block, offset, note)
    }

    /** Returns the paragraph or the cell of a table that [position] is in, or null in other blocks. */
    internal fun paragraphAt(position: TextPosition): Block.Paragraph? = when (val block = blockAt(position)) {
        is Block.Paragraph -> block
        is Block.Table -> block.cellAt(position.offset)?.paragraph
        else -> null
    }

    override fun equals(other: Any?): Boolean = other is Document && other.blocks == blocks && other.notes == notes

    override fun hashCode(): Int = 31 * blocks.hashCode() + notes.hashCode()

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

/**
 * A text that marks in the body or in other notes refer to.
 *
 * The layout draws a mark only at its place in the text that refers to the note. A number before the note itself is a
 * part of the text of the note.
 */
class Note(blocks: List<Block>) {
    val blocks: List<Block> = blocks.toList()

    override fun equals(other: Any?): Boolean = other is Note && other.blocks == blocks

    override fun hashCode(): Int = blocks.hashCode()
}

/** The text of the block, or null for a block that cannot have any. */
private val Block.text: String?
    get() =
        when (this) {
            is Block.Paragraph -> text
            is Block.Table -> text
            else -> null
        }

/** Returns the block with what [change] returns for each image in it, or that is the block. */
private fun Block.withImages(change: (Block.Image) -> Block.Image): Block = when (this) {
    is Block.Image -> change(this)
    is Block.Paragraph -> withImages(change)
    is Block.Table -> withParagraphs { it.withImages(change) }
    else -> this
}

private fun Block.Paragraph.withImages(change: (Block.Image) -> Block.Image): Block.Paragraph {
    if (runs.all { it.images.isEmpty() }) {
        return this
    }
    val runs =
        runs.map { run ->
            val images = run.images.mapValues { change(it.value) }
            TextRun(run.start, run.end, run.decoration.copy(images = images))
        }
    return Block.Paragraph(text, runs, noteMarks, endAlignments, givenHeading, caption, format)
}

/** Returns whether [offset] is in a surrogate pair or between a carriage return and its line feed. */
private fun String.hasCharacterAcross(offset: Int): Boolean =
    hasSurrogatePairAcross(offset) || (offset in 1 until length && this[offset - 1] == '\r' && this[offset] == '\n')

private fun String.hasSurrogatePairAcross(offset: Int): Boolean =
    offset in 1 until length && this[offset - 1].isHighSurrogate() && this[offset].isLowSurrogate()

/** The hash of values. A mark of the type before each one keeps the hashes of different values apart. */
private class ContentDigest {
    private val digest = MessageDigest.getInstance("SHA-256")

    fun addAll(vararg values: Any?) = values.forEach(::add)

    private fun add(value: Any?) {
        when (value) {
            null -> add('0', 0)

            is Int -> add('i', value)

            is Float -> add('f', value.toBits())

            is Boolean -> add('b', if (value) 1 else 0)

            is Enum<*> -> add(value.name)

            is String -> add(value)

            is List<*> -> {
                add('l', value.size)
                value.forEach(::add)
            }

            is Map<*, *> -> add(value.entries.sortedBy { it.key as String }.flatMap { listOf(it.key, it.value) })

            is Block.Paragraph -> addAll("paragraph", *value.values.toTypedArray())

            is Block.Image -> addAll("image", value.key, value.description, value.spansColumns)

            is Block.Table -> addAll("table", *value.values.toTypedArray())

            is Block.PageBreak -> add("pageBreak")

            is Note -> add(value.blocks)

            is NoteMark -> add(value.values)

            is EndAlignment -> add(value.values)

            // A format is how the content looks.
            is ParagraphFormat -> Unit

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
     *
     * The heading looks like a paragraph. A [format] with a larger [ParagraphFormat.scale] makes its characters larger
     * than those of the body.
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

    /** Appends the caption of the image or the table at [target]. Without one there, it is set like a paragraph. */
    fun caption(target: Caption, text: String, format: ParagraphFormat = ParagraphFormat.Default): Int =
        caption(target, format) { text(text) }

    fun caption(
        target: Caption,
        format: ParagraphFormat = ParagraphFormat.Default,
        build: ParagraphBuilder.() -> Unit
    ): Int = append(ParagraphBuilder().apply(build).build(format, target))

    /**
     * Appends an image of [width] by [height] pixels, or of an unknown size when either is null.
     *
     * @param description what the image shows, which screen readers read out.
     * @param spansColumns whether the image stands across all columns of the page.
     */
    fun image(
        key: String,
        width: Float? = null,
        height: Float? = null,
        description: String? = null,
        spansColumns: Boolean = false
    ): Int = append(Block.Image(key, width, height, description, spansColumns))

    /**
     * Appends a table.
     *
     * @param headerColumns the number of columns at the start that name the rows. When the columns do not fit beside
     * each other, those that name the rows stand again before the ones that follow below, unless a row of them takes more
     * than a half of a page.
     * @param alignments where the lines end in the cells of each column, from the first one. The others are
     * [TextAlignment.Start]. The format of the cell comes first.
     * @param scale the font size as a multiple of that of the body.
     * @param spansColumns whether the table stands across all columns of the page.
     */
    fun table(
        headerColumns: Int = 0,
        alignments: List<TextAlignment> = emptyList(),
        scale: Float = 0.8f,
        rules: TableRules = TableRules.Rows,
        spansColumns: Boolean = false,
        build: TableBuilder.() -> Unit
    ): Int = append(TableBuilder().apply(build).build(headerColumns, alignments, scale, rules, spansColumns))

    /** Ends the page that has a line or an image. The next block starts a page. */
    fun pageBreak(): Int = append(Block.PageBreak())

    private fun append(block: Block): Int {
        blocks += block
        return blocks.lastIndex
    }
}

class DocumentBuilder internal constructor() : BlocksBuilder() {
    private val notes = mutableListOf<Note>()

    /** Adds a note of one paragraph and returns its index for [ParagraphBuilder.noteMark]. */
    fun note(text: String, format: ParagraphFormat = ParagraphFormat.Default): Int = note { paragraph(text, format) }

    /** Adds a note and returns its index for [ParagraphBuilder.noteMark]. */
    fun note(build: BlocksBuilder.() -> Unit): Int {
        notes += Note(NoteBuilder().apply(build).blocks)
        return notes.lastIndex
    }

    internal fun build() = Document(blocks, notes)
}

private class NoteBuilder : BlocksBuilder()

/** A row with fewer cells than another one has empty cells at its end. */
@DocumentDsl
class TableBuilder internal constructor() {
    private val headerRows = mutableListOf<List<Block.Paragraph>>()
    private val rows = mutableListOf<List<Block.Paragraph>>()

    /** Appends a row after the other ones. A `\n` in a cell ends the line there. */
    fun row(vararg cells: String) = row { cells.forEach { cell(it) } }

    fun row(build: RowBuilder.() -> Unit) {
        rows += RowBuilder().apply(build).cells
    }

    /**
     * Appends a row to those that name the columns, which stand before the others and again at the start of each page of
     * the table, unless they take more than a half of it.
     */
    fun headerRow(vararg cells: String) = headerRow { cells.forEach { cell(it) } }

    fun headerRow(build: RowBuilder.() -> Unit) {
        headerRows += RowBuilder().apply(build).cells
    }

    internal fun build(
        headerColumns: Int,
        alignments: List<TextAlignment>,
        scale: Float,
        rules: TableRules,
        spansColumns: Boolean
    ): Block.Table {
        val rows = headerRows + rows
        val columnCount = rows.maxOfOrNull { it.size } ?: 0
        return Block.Table(
            paragraphs = rows.flatMap { row -> List(columnCount) { row.getOrElse(it) { Block.Paragraph.Empty } } },
            rowCount = rows.size,
            columnCount = columnCount,
            headerRows = headerRows.size,
            headerColumns = headerColumns.coerceAtMost(columnCount),
            alignments = List(columnCount) { alignments.getOrElse(it) { TextAlignment.Start } },
            scale = scale,
            rules = rules,
            spansColumns = spansColumns
        )
    }
}

@DocumentDsl
class RowBuilder internal constructor() {
    internal val cells = mutableListOf<Block.Paragraph>()

    fun cell(text: String, format: ParagraphFormat = ParagraphFormat.Default) = cell(format) { text(text) }

    fun cell(format: ParagraphFormat = ParagraphFormat.Default, build: ParagraphBuilder.() -> Unit) {
        cells += ParagraphBuilder().apply(build).build(format)
    }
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
    private val noteMarks = mutableListOf<NoteMark>()
    private val endAlignments = mutableListOf<EndAlignment>()

    /** The values of the enclosing calls of the functions with a block. */
    private var decoration = Decoration.None

    private var heading: Heading? = null

    fun text(text: String) = append(text, decoration)

    /**
     * Appends [base] with [ruby] beside it. An empty [ruby] is no ruby. The whole [ruby] stands on one line, also when
     * [base] is divided, and the `ruby` function with parts gives each part of a long word its own.
     */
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
     * Appends [text], which [image] is drawn in the place of. The image is one character with the height of a character
     * in horizontal lines, and with its width in vertical ones. An image of an unknown size is a square of one
     * character.
     */
    fun image(text: String, image: Block.Image) = append(text, decoration.copy(images = mapOf(text to image)))

    /**
     * Appends [text] as small characters at the upper side of the characters around it. In vertical lines, it is the
     * right side.
     */
    fun superscript(text: String) = superscript { text(text) }

    fun superscript(build: ParagraphBuilder.() -> Unit) =
        decorated(decoration.copy(scriptPosition = ScriptPosition.Superscript), build)

    /**
     * Appends [text] as small characters at the lower side of the characters around it. In vertical lines, it is the
     * left side.
     */
    fun subscript(text: String) = subscript { text(text) }

    fun subscript(build: ParagraphBuilder.() -> Unit) =
        decorated(decoration.copy(scriptPosition = ScriptPosition.Subscript), build)

    /**
     * Appends [text] as a note in two small lines within the line. A pair of `（）`, `〔〕`, or `［］` around the whole
     * [text] encloses both lines.
     */
    fun warichu(text: String) = warichu { text(text) }

    fun warichu(build: ParagraphBuilder.() -> Unit) = decorated(decoration.copy(isWarichu = true), build)

    /**
     * Appends a mark that refers to the note at [note]. The mark is not a part of the text, and it is in the fonts of
     * the paragraph, also within [decorated]. With an empty [text], the note belongs to this place and nothing is drawn.
     */
    fun noteMark(text: String, note: Int) {
        noteMarks += NoteMark(this.text.length, text, note)
    }

    /**
     * Appends what [build] appends, with the given decorations. A null keeps the decoration outside of [build].
     *
     * @param font the name of the fonts in [FontSet.named], or [FontSet.Unnamed] for those without a name.
     * @param scale the font size as a multiple of that of the paragraph.
     * @param emphasis the mark beside each character. Ruby is between the characters and the marks.
     * @param underline the line along the characters.
     * @param orientation how the characters stand in vertical lines. Without one, the orientation of letters,
     * digits, and signs of half the width depends on the word that they are in.
     * @param images the images that are drawn in the place of characters, each with the characters. Where the
     * characters of two images overlap, the first one is drawn, and the longer one of two with the same start.
     */
    fun decorated(
        font: String? = null,
        scale: Float? = null,
        emphasis: Emphasis? = null,
        underline: Underline? = null,
        orientation: TextOrientation? = null,
        images: Map<String, Block.Image>? = null,
        build: ParagraphBuilder.() -> Unit
    ) {
        val outer = decoration
        val inner =
            outer.copy(
                font = font ?: outer.font,
                scale = scale ?: outer.scale,
                emphasis = emphasis ?: outer.emphasis,
                underline = underline ?: outer.underline,
                orientation = orientation ?: outer.orientation,
                images = images?.toMap() ?: outer.images
            )
        decorated(inner, build)
    }

    private fun decorated(inner: Decoration, build: ParagraphBuilder.() -> Unit) {
        val outer = decoration
        decoration = inner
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

    /**
     * Moves the text that is appended later to the end of its line, up to the next line end or the next call. The text
     * ends [indent] ems of the body before the end of the line. When it does not fit after the text before it, it is at
     * the end of the next line. In a paragraph with [ParagraphFormat.isCutIn], it follows the text before it as if it
     * were one text.
     */
    fun alignEnd(indent: Float = 0f) {
        endAlignments += EndAlignment(text.length, indent)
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
        val noteMarks = noteMarks.map { NoteMark(boundary(it.offset), it.text, it.note) }
        val endAlignments = endAlignments.map { EndAlignment(boundary(it.offset), it.indent) }
        val heading = heading?.takeIf { caption == null }?.let { Heading(it.level, it.start, boundary(it.end)) }
        val visibleRuns = runs.filter { it.isDecorated || it.start < it.end }
        return Block.Paragraph(text, visibleRuns, noteMarks, endAlignments, heading, caption, format)
    }
}

/**
 * The font size of a paragraph, and where its lines stand. By default, they are those of the body: the lines fill their
 * length, and no space is around the paragraph. Two formats with equal values are equal.
 *
 * The space before a larger paragraph is that between two lines of the body, or half of its own font size when that is
 * more. The body after it goes on at the places of its lines, so that a heading that is only larger can have more space
 * after it than before it. With a [lineSpan], both are equal.
 *
 * @param font the name of the fonts in [FontSet.named]. With null or [FontSet.Unnamed], they are those without a name.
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
 * @param isCutIn whether the paragraph stands at the start of the lines of the paragraphs that follow, which are
 * shorter beside it. Without a paragraph or enough length beside it, it stands on lines of its own.
 * @param spansColumns whether the paragraph stands across all columns of the page.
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
    val isCutIn: Boolean = false,
    val spansColumns: Boolean = false,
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
                isCutIn,
                spansColumns,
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
    /** Text that starts on a line of its own, or that is in a cell of a table. */
    class Paragraph internal constructor(
        /** The text without ruby and the marks of notes. */
        val text: String,
        val runs: List<TextRun>,
        /** The marks of notes in the order of the text. */
        val noteMarks: List<NoteMark>,
        /** The places from which the text is at the end of its line, in the order of the text. */
        val endAlignments: List<EndAlignment>,
        /** The heading as it was given, whose title can be empty. */
        internal val givenHeading: Heading?,
        /** Which block the paragraph is the caption of. */
        val caption: Caption?,
        val format: ParagraphFormat
    ) : Block() {
        /** The heading that the paragraph is or starts with. */
        val heading: Heading? get() = givenHeading?.takeIf { it.start < it.end }

        /** The places in [text] that images are drawn in, in their order. */
        private val placesOfImages: List<IntRange> = runs.flatMap { it.placesOfImages(text) }

        internal val values get() = listOf(text, runs, noteMarks, endAlignments, givenHeading, caption, format)

        /**
         * Returns the start of the character that [offset] is in. A carriage return with its line feed is one
         * character, and so is the text of an image.
         */
        internal fun startOfCharacterAt(offset: Int): Int {
            val inText = offset.coerceIn(0, text.length)
            val image = placesOfImages.firstOrNull { inText <= it.last + 1 }
            return when {
                image != null && inText in image -> image.first
                image != null && inText == image.last + 1 -> inText
                text.hasCharacterAcross(inText) -> inText - 1
                else -> inText
            }
        }

        override fun equals(other: Any?): Boolean = other is Paragraph && other.values == values

        override fun hashCode(): Int = values.hashCode()

        internal companion object {
            val Empty = Paragraph("", emptyList(), emptyList(), emptyList(), null, null, ParagraphFormat.Default)
        }
    }

    /**
     * An image between two paragraphs, or in the place of characters.
     *
     * The size is unknown when [width] or [height] is null. Between two paragraphs, such an image takes a whole page, or
     * a square as wide as the lines of a continuous frame. In the place of characters, it is a square of one character.
     * A length that is not a finite positive number is an error of the layout.
     *
     * @param key the name by which the app finds the image again.
     * @param width the width in pixels, or null while it is unknown. In the place of characters, only the ratio to
     * [height] matters.
     * @param height the height in pixels, or null while it is unknown.
     * @param description what the image shows, which screen readers read out. In the place of characters, null stands
     * for the characters.
     * @param spansColumns whether the image stands across all columns of the page. In the place of characters, it has
     * no effect.
     */
    class Image(
        val key: String,
        val width: Float? = null,
        val height: Float? = null,
        val description: String? = null,
        val spansColumns: Boolean = false
    ) : Block() {
        private val values get() = listOf(key, width, height, description, spansColumns)

        override fun equals(other: Any?): Boolean = other is Image && other.values == values

        override fun hashCode(): Int = values.hashCode()
    }

    /** Text in rows and columns. */
    class Table internal constructor(
        /** Those of the cells of the rows one after another. All rows have [columnCount] cells. */
        private val paragraphs: List<Paragraph>,
        /** The number of rows, with those that name the columns. */
        val rowCount: Int,
        val columnCount: Int,
        /** The number of rows at the start that name the columns. */
        val headerRows: Int,
        /** The number of columns at the start that name the rows. */
        val headerColumns: Int,
        /** Where the lines end in the cells of each column. */
        val alignments: List<TextAlignment>,
        val scale: Float,
        val rules: TableRules,
        val spansColumns: Boolean
    ) : Block() {
        /** The start of each cell in [text]. */
        private val starts = IntArray(paragraphs.size)

        /**
         * The text of the cells from the first row to the last one, with `\t` between two cells of a row and `\n`
         * between two rows.
         */
        val text: String =
            buildString {
                paragraphs.forEachIndexed { index, paragraph ->
                    if (index > 0) {
                        append(if (index % columnCount == 0) '\n' else '\t')
                    }
                    starts[index] = length
                    append(paragraph.text)
                }
            }

        internal val values
            get() =
                listOf(
                    paragraphs,
                    rowCount,
                    columnCount,
                    headerRows,
                    headerColumns,
                    alignments,
                    scale,
                    rules,
                    spansColumns
                )

        /** Returns the cell, or null outside the table. */
        fun cell(row: Int, column: Int): TableCell? =
            if (row in 0 until rowCount && column in 0 until columnCount) cellOf(row * columnCount + column) else null

        /**
         * Returns the cell with the character at [offset] in [text], or with the end before it. Returns null without
         * cells.
         */
        fun cellAt(offset: Int): TableCell? {
            val index = starts.binarySearch(offset.coerceAtLeast(0))
            return if (starts.isEmpty()) null else cellOf(if (index < 0) -index - 2 else index)
        }

        private fun cellOf(index: Int): TableCell {
            val paragraph = paragraphs[index]
            val start = starts[index]
            return TableCell(index / columnCount, index % columnCount, start, start + paragraph.text.length, paragraph)
        }

        /** Returns the table with what [change] returns for each cell. */
        internal fun withParagraphs(change: (Paragraph) -> Paragraph): Table = Table(
            paragraphs.map(change),
            rowCount,
            columnCount,
            headerRows,
            headerColumns,
            alignments,
            scale,
            rules,
            spansColumns
        )

        /** Returns the part of [text] in the form of [Document.textForCopy]. */
        internal fun textForCopy(start: Int, end: Int): String {
            val cells = starts.indices.map(::cellOf).filter { it.start <= end && start <= it.end }
            if (cells.size < 2) {
                return text.substring(start, end)
            }
            return buildString {
                for ((index, cell) in cells.withIndex()) {
                    if (index > 0) {
                        // The separator before the cell.
                        append(text[cell.start - 1])
                    }
                    val part = text.substring(maxOf(cell.start, start), minOf(cell.end, end))
                    append(if (part.any { it in "\t\n\r\"" }) "\"${part.replace("\"", "\"\"")}\"" else part)
                }
            }
        }

        override fun equals(other: Any?): Boolean = other is Table && other.values == values

        override fun hashCode(): Int = values.hashCode()
    }

    class PageBreak internal constructor() : Block() {
        override fun equals(other: Any?): Boolean = other is PageBreak

        override fun hashCode(): Int = 0
    }
}

/** A cell of a table, from [start] to [end] in UTF-16 units of [Block.Table.text]. */
class TableCell internal constructor(
    /** The number of rows before the cell, with those that name the columns. */
    val row: Int,
    /** The number of columns before the cell. */
    val column: Int,
    val start: Int,
    val end: Int,
    /** The text of the cell. */
    val paragraph: Block.Paragraph
) {
    private val values get() = listOf(row, column, start, end, paragraph)

    override fun equals(other: Any?): Boolean = other is TableCell && other.values == values

    override fun hashCode(): Int = values.hashCode()
}

/** The rules of a table. */
enum class TableRules {
    /** Before the first row, between two rows, and after the last row. */
    Rows,

    /** Before the first row, after the rows that name the columns, and after the last row. */
    Header,

    /** Around every cell. */
    Grid,
    None
}

/** A mark in a paragraph that refers to a note. */
class NoteMark internal constructor(
    /** The number of UTF-16 units of the paragraph before the mark. */
    val offset: Int,
    /** The characters of the mark. */
    val text: String,
    /**
     * The index of the note in [Document.notes]. A document can lack the note. The mark is then drawn like the others,
     * and [TextHit.noteOfMark] has this index too.
     */
    val note: Int
) {
    internal val values get() = listOf(offset, text, note)

    override fun equals(other: Any?): Boolean = other is NoteMark && other.values == values

    override fun hashCode(): Int = values.hashCode()
}

/** A place in a paragraph from which the text is at the end of its line. */
class EndAlignment internal constructor(
    /** The number of UTF-16 units of the paragraph before the place. */
    val offset: Int,
    /** The space between the text and the end of its line as a multiple of the font size of the body. */
    val indent: Float
) {
    internal val values get() = listOf(offset, indent)

    override fun equals(other: Any?): Boolean = other is EndAlignment && other.values == values

    override fun hashCode(): Int = values.hashCode()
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

/** The image or the table that a paragraph is the caption of. The two share a page when they fit. */
enum class Caption {
    /** The block before the paragraph. Only other captions of it may stand between the two. */
    OfPrevious,

    /** The block after the paragraph. Only other captions of it may stand between the two. */
    OfNext
}

/** A part of a paragraph with one decoration, from [start] to [end] in UTF-16 units. */
class TextRun internal constructor(val start: Int, val end: Int, internal val decoration: Decoration) {
    /**
     * The name of the fonts in [FontSet.named], [FontSet.Unnamed] for those without a name, or null for those of the
     * paragraph.
     */
    val font: String? get() = decoration.font

    /** The font size as a multiple of that of the paragraph. */
    val scale: Float get() = decoration.scale

    /** Whether the characters are a superscript or a subscript. The font size is then that of [scale] times 0.6. */
    val scriptPosition: ScriptPosition? get() = decoration.scriptPosition

    /**
     * Whether the characters are a note in two small lines within the line. The font size is then that of [scale] times
     * 0.6.
     */
    val isWarichu: Boolean get() = decoration.isWarichu
    val ruby: Ruby? get() = decoration.ruby
    val emphasis: Emphasis? get() = decoration.emphasis
    val underline: Underline? get() = decoration.underline

    /** How letters, digits, and signs of half the width stand in vertical lines, or null when it depends on their word. */
    val orientation: TextOrientation? get() = decoration.orientation

    /** The images that are drawn in the place of characters, each with the characters. */
    val images: Map<String, Block.Image> get() = decoration.images

    internal val isDecorated: Boolean get() = decoration != Decoration.None

    internal val values
        get() =
            listOf(start, end, font, scale, scriptPosition, isWarichu, ruby, emphasis, underline, orientation, images)

    /** Returns the places in [text], which is that of the paragraph, in which the layout puts [images]. */
    internal fun placesOfImages(text: String): List<IntRange> {
        if (images.isEmpty()) {
            return emptyList()
        }
        // The layout has the same texts.
        val base = text.substring(start, end).replaceLoneSurrogates()
        val replaced = images.keys.map { it.replaceLoneSurrogates() }.filter { it.isNotEmpty() }
        return buildList {
            var offset = 0
            while (offset < base.length) {
                val length = replaced.filter { base.startsWith(it, offset) }.maxOfOrNull { it.length }
                if (length != null) {
                    add(start + offset until start + offset + length)
                }
                offset += length ?: 1
            }
        }
    }

    override fun equals(other: Any?): Boolean = other is TextRun && other.values == values

    override fun hashCode(): Int = values.hashCode()
}

/** How the characters of a [TextRun] are set, and what stands beside them. */
internal data class Decoration(
    val font: String? = null,
    val scale: Float = 1f,
    val scriptPosition: ScriptPosition? = null,
    val isWarichu: Boolean = false,
    val ruby: Ruby? = null,
    val emphasis: Emphasis? = null,
    val underline: Underline? = null,
    val orientation: TextOrientation? = null,
    val images: Map<String, Block.Image> = emptyMap()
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

/** The side of the characters around it that a small character is at. */
enum class ScriptPosition {
    /** The upper side of horizontal lines, and the right side of vertical ones. */
    Superscript,

    /** The lower side of horizontal lines, and the left side of vertical ones. */
    Subscript
}

/** A line along the characters: at the right of vertical ones, and below horizontal ones. */
enum class Underline {
    /** One line without gaps. */
    Solid
}

/** How characters stand in a vertical line. */
enum class TextOrientation {
    /** Letters, digits, and signs of half the width upright, one below another. */
    Upright,

    /** Letters, digits, and signs of half the width turned clockwise by 90 degrees. */
    Sideways,

    /**
     * All characters of the run upright side by side in one em, like one character of the text. Letters,
     * digits, and signs of full width have their forms of half the width, and brackets have no blank half.
     * Wider characters shrink together to one em. Each of two adjacent runs has an em, and so has each part
     * of a run with a ruby beside each part. An image in the run stands between two groups of characters. The
     * brackets around the whole text of a warichu enclose both lines as in other runs. It has no effect on the
     * superscripts and the subscripts of Western characters. In horizontal lines, the run is set as without an
     * orientation, and characters of full width keep their width.
     */
    Combined
}
