package me.yu7400ki.koton.aozora.text

/** The format of the lines between two annotations. The lengths are in characters. */
internal data class BlockStyle(
    val indent: Float = 0f,
    /** The distance of the first line of a paragraph from [indent], and that of the others. */
    val firstIndent: Float = 0f,
    val restIndent: Float = 0f,
    val endIndent: Float = 0f,
    val isAtEnd: Boolean = false,
    val scale: Float = 1f,
    val isBold: Boolean = false
)

/** A line of the file with its format, after [blankLines] lines without a text. */
internal class Paragraph(val line: Line, val style: BlockStyle, val blankLines: Int, val heading: HeadingKind? = null)

/** Reads the lines of the text in their order, and gives the paragraphs and images of these to [writer]. */
internal class BlockReader(
    private val lines: LineReader,
    private val writer: BookWriter,
    private val onUnknownAnnotation: (String) -> Unit
) {
    /** Lines that are one block together. [openedWith] has all names in the annotation that opened it. */
    private class Group(val openedWith: List<String>, val close: (List<Paragraph>) -> Unit) {
        val paragraphs = mutableListOf<Paragraph>()

        /** The end of an annotation can have only one of its names, without the number of this. */
        fun isEndedBy(name: String) = name.isNotEmpty() && openedWith.any { it.endsWith(name) }
    }

    private var style = BlockStyle()
    private var blankLines = 0

    /** The groups that are open, by the names of their annotations. The last one has the next line. */
    private val groups = LinkedHashMap<String, Group>()

    fun read(text: String) {
        val line = lines.read(text)
        line.blockAnnotations.forEach { if (!annotate(it)) onUnknownAnnotation(it) }
        when {
            line.cells.isNotEmpty() -> addImages(line)
            text.isBlank() -> blankLines += 1
        }
    }

    /** Ends the groups that the file leaves open. The next page ends the middle of a page, which needs no annotation. */
    fun finish() {
        while (groups.isNotEmpty()) leaveOpen()
    }

    private fun annotate(annotation: String): Boolean {
        when {
            annotation in pageBreaks -> {
                blankLines = 0
                betweenGroups(writer::pageBreak)
            }

            annotation.removePrefix(START) == MIDDLE_OF_PAGE || annotation == "左右中央" -> {
                finish()
                groups[MIDDLE_OF_PAGE] = Group(listOf(MIDDLE_OF_PAGE), writer::middleOfPage)
            }

            annotation.startsWith(START) -> {
                val names = annotation.removePrefix(START).split('、')
                return names.map { open(it, names) }.all { it }
            }

            annotation.endsWith(END) -> {
                val names = annotation.removePrefix("ここで").removeSuffix(END).split('、')
                val group = groups.entries.lastOrNull { (_, group) -> names.any(group::isEndedBy) }?.key
                val isKnown = names.map { it == group || close(it) }.all { it }
                group?.let(::closeGroup)
                return isKnown
            }

            else -> return false
        }
        return true
    }

    /** Applies one of the [names] in an annotation. */
    private fun open(name: String, names: List<String>): Boolean {
        val indent = indent.find(name)?.let { numberOf(it.groupValues[1])?.toFloat() }
        val restIndent = restIndent.find(name)?.let { numberOf(it.groupValues[1])?.toFloat() }
        val distanceFromEnd = distanceFromEndOf(name)
        val scale = scaleOf(name)
        val heading = headingOf(name)
        when {
            indent != null -> style = style.copy(indent = indent, firstIndent = 0f, restIndent = 0f)

            name == "改行天付き" -> style = style.copy(indent = 0f, firstIndent = 0f, restIndent = 0f)

            restIndent != null -> {
                val least = minOf(style.indent, restIndent)
                style = style.copy(indent = least, firstIndent = style.indent - least, restIndent = restIndent - least)
            }

            distanceFromEnd != null -> style = style.copy(endIndent = distanceFromEnd, isAtEnd = style.indent == 0f)

            scale != null -> style = style.copy(scale = scale)

            name == "太字" -> style = style.copy(isBold = true)

            name == "罫囲み" -> {
                finish()
                groups[name] = Group(names, writer::frame)
            }

            name == CAPTION -> openGroup(name, names) { add(join(it, isCaption = true)) }

            heading != null -> openGroup(name, names) { add(join(it, heading)) }

            // The lines are as long as those of the page, and have its direction.
            withoutForm.containsMatchIn(name) -> Unit

            else -> return lines.open(name)
        }
        return true
    }

    private fun close(name: String): Boolean {
        when {
            name.endsWith("字下げ") -> style = BlockStyle(scale = style.scale, isBold = style.isBold)
            name.endsWith("字上げ") || name == "地付き" -> style = style.copy(endIndent = 0f, isAtEnd = false)
            name.endsWith("な文字") -> style = style.copy(scale = 1f)
            name == "太字" -> style = style.copy(isBold = false)
            withoutForm.containsMatchIn(name) -> Unit
            else -> return lines.close(name)
        }
        return true
    }

    private fun openGroup(name: String, names: List<String>, close: (List<Paragraph>) -> Unit) {
        while (name in groups) leaveOpen()
        groups[name] = Group(names, close)
    }

    /** Closes the group with [name] and those within it, which have no end of their own. */
    private fun closeGroup(name: String) {
        while (groups.keys.last() != name) leaveOpen()
        closeLastGroup()
    }

    /** Closes the last group without an annotation for its end. */
    private fun leaveOpen() {
        val name = groups.keys.last()
        if (name != MIDDLE_OF_PAGE) onUnknownAnnotation(START + name)
        closeLastGroup()
    }

    private fun closeLastGroup() {
        val group = groups.remove(groups.keys.last())!!
        if (group.paragraphs.isNotEmpty()) group.close(group.paragraphs)
    }

    /** Writes what no group can have. The lines after it are groups of their own, and not in the middle of the page. */
    private fun betweenGroups(write: () -> Unit) {
        val open = groups.toMap() - MIDDLE_OF_PAGE
        while (groups.isNotEmpty()) closeLastGroup()
        write()
        open.mapValuesTo(groups) { (_, group) -> Group(group.openedWith, group.close) }
    }

    private fun join(paragraphs: List<Paragraph>, heading: HeadingKind? = null, isCaption: Boolean = false): Paragraph {
        val first = paragraphs.first()
        val line = Line.join(paragraphs.map { it.line })
        line.isCaption = isCaption
        return Paragraph(line, first.style, first.blankLines, heading)
    }

    /** Puts the images of [line] that are not signs before the paragraph of its other characters. */
    private fun addImages(line: Line) {
        val images = line.cells.indices.filter { writer.isFigure(line.cells[it]) }
        for (index in images) {
            betweenGroups { writer.figure(line.cells[index].image!!, takeBlankLines()) }
        }
        if (images.size < line.cells.size) add(if (images.isEmpty()) line else line.without(images.toSet()))
    }

    private fun add(line: Line) {
        val style = line.indent?.let { style.copy(indent = it, firstIndent = 0f, restIndent = 0f) } ?: style
        val (range, heading) = line.heading ?: return add(Paragraph(line, style, takeBlankLines()))
        if (heading.shape != HeadingShape.CutIn) return add(Paragraph(line, style, takeBlankLines(), heading))
        add(Paragraph(line.part(0..range.last), style, takeBlankLines(), heading))
        // The space between the heading and the text beside it is that of the heading.
        val start = (range.last + 1..line.cells.lastIndex).firstOrNull { line.cells[it].text.isNotBlank() } ?: return
        add(Paragraph(line.part(start..line.cells.lastIndex), style, 0))
    }

    private fun add(paragraph: Paragraph) {
        val group = groups.values.lastOrNull()
        if (group == null) writer.paragraph(paragraph) else group.paragraphs += paragraph
    }

    private fun takeBlankLines(): Int = blankLines.also { blankLines = 0 }

    private companion object {
        const val START = "ここから"
        const val END = "終わり"
        const val MIDDLE_OF_PAGE = "ページの左右中央"
        const val CAPTION = "キャプション"
        val pageBreaks = setOf("改ページ", "改頁", "改丁", "改見開き", "改段")
        val indent = Regex("^(?:本文より|さらに)?($NUMBER)字下げ$")
        val restIndent = Regex("^折り返して($NUMBER)字下げ$")
        val withoutForm = Regex("^(横組み|横書き|斜体|(?:$NUMBER)?字詰め?|(?:$NUMBER)?段組み?|段間に罫|ページの左右中央)$")
    }
}
