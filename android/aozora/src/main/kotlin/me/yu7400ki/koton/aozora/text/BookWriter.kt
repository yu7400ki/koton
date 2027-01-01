package me.yu7400ki.koton.aozora.text

import me.yu7400ki.koton.Caption
import me.yu7400ki.koton.DocumentBuilder
import me.yu7400ki.koton.ParagraphBuilder
import me.yu7400ki.koton.ParagraphFormat
import me.yu7400ki.koton.ScriptPosition
import me.yu7400ki.koton.TableRules
import me.yu7400ki.koton.TextAlignment
import me.yu7400ki.koton.TextOrientation
import me.yu7400ki.koton.Underline

/** Appends the paragraphs and the images of a work to a document of koton. */
internal class BookWriter(
    private val document: DocumentBuilder,
    private val images: Images,
    private val isContinuous: Boolean
) {
    /** Appends the title as one block. The subtitle and the authors stand on lines of their own. */
    fun title(title: BookTitle, isVertical: Boolean) {
        val format =
            ParagraphFormat(
                scale = TITLE_SCALE,
                indent = if (isVertical) TITLE_INDENT else HORIZONTAL_TITLE_INDENT,
                alignment = TextAlignment.Start,
                linesAfter = LINES_AFTER_TITLE
            )
        document.heading(level = 1, format) {
            text(title.title)
            if (title.subtitle.isNotEmpty()) decorated(scale = SUBTITLE_SCALE) { text("\n${title.subtitle}") }
            if (title.authors.isNotEmpty()) {
                decorated(scale = SUBTITLE_SCALE) {
                    text("\n")
                    alignEnd(AUTHORS_END_INDENT)
                    text(title.authors)
                }
            }
        }
    }

    fun pageBreak() {
        document.pageBreak()
    }

    /** Whether the image of [cell] stands between two paragraphs. */
    fun isFigure(cell: Cell): Boolean = cell.isInserted && cell.image != null && images.isFigure(cell.image)

    /** Appends the image, or its description when the work comes without it. */
    fun figure(annotation: ImageAnnotation, blankLines: Int) {
        val image = images.find(annotation)
        if (image == null) {
            val format = ParagraphFormat(scale = CAPTION_SCALE, linesBefore = linesFor(blankLines))
            document.paragraph(annotation.description, format)
        } else {
            blankLines(blankLines)
            document.image(image.key, image.width, image.height, image.description)
        }
    }

    /** Appends the paragraph, which takes the place of [lineSpan] lines, or of those for its kind with null. */
    fun paragraph(paragraph: Paragraph, lineSpan: Int? = null) {
        val line = paragraph.line
        val format = formatOf(paragraph, lineSpan)
        val heading = paragraph.heading
        val scale = line.scale()
        when {
            line.isCaption -> document.caption(Caption.OfPrevious, format) { line(line, scale) }
            heading == null -> document.paragraph(format) { line(line, scale) }
            paragraph.goesOnAfterHeading() -> document.paragraph(format) { runInHeading(line, heading, scale) }
            else -> document.heading(heading.level, format) { line(line, scale) }
        }
    }

    /** Appends the paragraphs in a frame, which is a table with one cell. */
    fun frame(paragraphs: List<Paragraph>) {
        blankLines(paragraphs.first().blankLines)
        document.table(scale = 1f, rules = TableRules.Grid) {
            row { cell(ParagraphFormat(lineHeightRatio = FRAME_LINE_HEIGHT)) { lines(paragraphs) } }
        }
    }

    /**
     * Appends the paragraphs in the middle of a page. They are one paragraph as high as a page, whose lines koton sets
     * in the middle of its height. Several paragraphs with different formats stand at the start of the page.
     */
    fun middleOfPage(paragraphs: List<Paragraph>) {
        val lineSpan = if (isContinuous) null else WHOLE_PAGE
        val only = paragraphs.singleOrNull()?.takeIf { !it.line.isCaption }
        if (only != null) return paragraph(Paragraph(only.line, only.style, 0, only.heading), lineSpan)
        val style = paragraphs.first().style
        val haveOneFormat =
            paragraphs.all {
                val isPlain = it.heading == null && !it.line.isCaption
                isPlain && it.style.copy(indent = style.indent) == style
            }
        if (!haveOneFormat) return paragraphs.forEach(::paragraph)
        val format =
            ParagraphFormat(
                font = if (style.isBold) BOLD_FONT else null,
                scale = style.scale,
                lineSpan = lineSpan,
                indent = minOf(paragraphs.minOf { it.style.indent }, MAX_INDENT)
            )
        document.paragraph(format) { lines(paragraphs) }
    }

    private fun blankLines(count: Int) = repeat(linesFor(count)) { document.paragraph("") }

    private fun linesFor(blankLines: Int): Int = minOf(blankLines, MAX_BLANK_LINES)

    /** Whether the line has a text after its heading, such as the name of the author at the end of the line. */
    private fun Paragraph.goesOnAfterHeading(): Boolean {
        val end = line.heading?.first?.last ?: return false
        return heading?.shape == HeadingShape.RunIn || line.tails.any { (start, _) -> start > end }
    }

    private fun formatOf(paragraph: Paragraph, lineSpan: Int?): ParagraphFormat {
        val style = paragraph.style
        val shape = paragraph.heading?.shape
        if (shape == HeadingShape.CutIn) return ParagraphFormat(font = BOLD_FONT, isCutIn = true)
        val heading = paragraph.heading?.takeIf { shape == HeadingShape.Block }?.format
        val isOnlyHeading = heading != null && !paragraph.goesOnAfterHeading()
        val scaleOfKind =
            when {
                isOnlyHeading -> heading.first
                paragraph.line.isCaption -> CAPTION_SCALE
                else -> 1f
            }
        val scale = style.scale * paragraph.line.scale() * scaleOfKind
        val font = if (isOnlyHeading || style.isBold) BOLD_FONT else null
        val linesBefore = linesFor(paragraph.blankLines)
        return if (style.isAtEnd) {
            ParagraphFormat(
                font = font,
                scale = scale,
                lineSpan = lineSpan ?: heading?.second,
                endIndent = minOf(style.endIndent, MAX_INDENT),
                alignment = TextAlignment.End,
                linesBefore = linesBefore
            )
        } else {
            ParagraphFormat(
                font = font,
                scale = scale,
                lineSpan = lineSpan ?: heading?.second,
                indent = minOf(style.indent, MAX_INDENT),
                endIndent = minOf(style.endIndent, MAX_INDENT),
                firstIndent = style.firstIndent,
                restIndent = style.restIndent,
                linesBefore = linesBefore
            )
        }
    }

    /** Returns the font size that all characters of the line share, or that of the text. */
    private fun Line.scale(): Float =
        cells.filter { it.text != "\n" }.map { it.style.scale }.distinct().singleOrNull() ?: 1f

    private fun ParagraphBuilder.runInHeading(line: Line, heading: HeadingKind, scale: Float) {
        val end = line.heading!!.first.last
        val scaleOfHeading = if (heading.shape == HeadingShape.Block) heading.format.first else 1f
        line.restyle(0..end) { it.copy(isBold = true, scale = it.scale * scaleOfHeading) }
        line(line.part(0..end), scale)
        runInHeading(heading.level)
        line(line.part(end + 1..line.cells.lastIndex), scale)
    }

    private fun ParagraphBuilder.lines(paragraphs: List<Paragraph>) {
        for ((index, paragraph) in paragraphs.withIndex()) {
            if (index > 0) text("\n".repeat(paragraph.blankLines + 1))
            line(paragraph.line, scale = 1f)
        }
    }

    /** Appends the characters of [line] to a paragraph with the font size [scale]. */
    private fun ParagraphBuilder.line(line: Line, scale: Float) {
        var start = 0
        while (start < line.cells.size) {
            val tail = line.tails.findLast { (index, _) -> index == start }
            if (tail != null) alignEnd(minOf(tail.second, MAX_INDENT))
            val next = line.rubies.firstOrNull { (range, _) -> range.last >= start }
            val ruby = next?.takeIf { (range, _) -> range.first <= start }
            val limit = minOf(next?.first?.first ?: line.cells.size, line.tailAfter(start))
            val end = if (ruby == null) line.endOfRun(start, limit) else ruby.first.last + 1
            val cells = line.cells.subList(start, end)
            styled(cells, scale) { text -> if (ruby == null) text(text) else ruby(text, ruby.second) }
            for (note in cells.mapNotNull(::noteOf)) noteMark(NOTE_MARK, document.note(note))
            start = end
        }
    }

    private fun Line.tailAfter(start: Int): Int = tails.map { it.first }.firstOrNull { it > start } ?: cells.size

    /** Returns the end of the cells from [start] that one call can append. */
    private fun Line.endOfRun(start: Int, limit: Int): Int {
        val isAlone = { cell: Cell -> cell.image != null || cell.note != null }
        val first = cells[start]
        if (isAlone(first)) return start + 1
        return (start until limit).firstOrNull { cells[it].style != first.style || isAlone(cells[it]) } ?: limit
    }

    private fun noteOf(cell: Cell): String? =
        cell.note ?: cell.image?.takeIf { images.find(it) == null }?.let { describeUnknown(it.description) }

    /** Appends the text of [cells] by [append], with the look of the first one. */
    private fun ParagraphBuilder.styled(cells: List<Cell>, scale: Float, append: ParagraphBuilder.(String) -> Unit) {
        val style = cells.first().style
        val text = cells.joinToString("") { it.text }
        val images = cells.mapNotNull { cell -> cell.image?.let(images::find)?.let { cell.text to it } }.toMap()
        // koton has one orientation for all characters with a ruby.
        val isAcrossLine = style.acrossLine != null && cells.all { it.style.acrossLine == style.acrossLine }
        decorated(
            font = if (style.isBold) BOLD_FONT else null,
            scale = (style.scale / scale).takeIf { it != 1f },
            emphasis = style.emphasis,
            underline = if (style.isUnderlined) Underline.Solid else null,
            orientation = if (isAcrossLine) TextOrientation.Combined else null,
            images = images.ifEmpty { null }
        ) {
            when {
                style.script == ScriptPosition.Superscript -> superscript { append(text) }
                style.script == ScriptPosition.Subscript -> subscript { append(text) }
                style.isWarichu -> warichu { append(text) }
                else -> append(text)
            }
        }
    }

    private companion object {
        /** The indents of a book can leave a few characters of a line on the page of a phone. */
        const val MAX_INDENT = 8f
        const val MAX_BLANK_LINES = 5
        const val TITLE_SCALE = 1.5f

        /** The space before the title in characters of the body, which is that of two characters of the title. */
        const val TITLE_INDENT = 3f

        /** The space before the title in horizontal lines, which is that before the first line of a paragraph. */
        const val HORIZONTAL_TITLE_INDENT = 1f
        const val LINES_AFTER_TITLE = 2

        /** The space between the authors and the end of the line, in characters of the body. */
        const val AUTHORS_END_INDENT = 1f

        /** The font size of the subtitle and the authors as a multiple of that of the title. */
        const val SUBTITLE_SCALE = 0.7f
        const val CAPTION_SCALE = 0.8f
        const val FRAME_LINE_HEIGHT = 1.8f
        const val NOTE_MARK = "＊"

        /** More lines than any page has, for which koton takes those of the page. */
        const val WHOLE_PAGE = 999

        /** The font size and the number of lines of the headings from the highest level. */
        val headingFormats = listOf(1.5f to 4, 1.25f to 3, 1f to 2)
        val HeadingKind.format get() = headingFormats[level - 1]
    }
}
