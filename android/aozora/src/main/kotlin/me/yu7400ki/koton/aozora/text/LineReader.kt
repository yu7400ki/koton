package me.yu7400ki.koton.aozora.text

import me.yu7400ki.koton.ScriptPosition

/** Reads the lines of a file in their order. An annotation can change the look of characters across lines. */
internal class LineReader(private val notations: NotationReader, private val onUnknownAnnotation: (String) -> Unit) {
    /** What changes the characters between two annotations, by the name of these. */
    private val openStyles = LinkedHashMap<String, (Style) -> Style>()

    /** The look of the characters that follow. */
    private var style = Style()
    private var line = Line()
    private var startOfRuby: Int? = null

    /** The start of the characters that an annotation at their end puts a text beside. */
    private var startOfAnnotated: Int? = null
    private var startAcrossLine: Int? = null
    private var startOfHeading: Pair<Int, HeadingKind>? = null
    private var rangesAcrossLine = 0

    fun read(text: String): Line {
        line = Line()
        startOfRuby = null
        startOfAnnotated = null
        notations.read(text).forEach(::read)
        endAcrossLine()
        endHeading()
        encloseWarichu()
        return line
    }

    /** Changes the look of the characters until [close] has the same name. */
    fun open(name: String): Boolean {
        open(nameOfRange(name), styleChangeOf(name) ?: return false)
        return true
    }

    private fun open(name: String, change: (Style) -> Style) {
        openStyles[name] = change
        style = change(style)
    }

    fun close(name: String): Boolean {
        openStyles.remove(name) ?: return false
        style = openStyles.values.fold(Style()) { style, change -> change(style) }
        return true
    }

    private fun read(notation: Notation) {
        when (notation) {
            is Notation.Character -> line.cells += Cell(notation.text, style)
            is Notation.UnknownCharacter -> addUnknown(notation.description)
            is Notation.ImageCharacter -> line.cells += Cell(UNKNOWN_CHARACTER, style, image = notation.image)
            is Notation.RubyBase -> startOfRuby = startOfRuby ?: line.cells.size
            is Notation.Ruby -> addRuby(notation.text)
            is Notation.Annotation -> annotate(notation.text)
        }
    }

    private fun addUnknown(description: String) {
        line.cells += Cell(UNKNOWN_CHARACTER, style, note = describeUnknown(description))
    }

    private fun addRuby(text: String) {
        val start = startOfRuby ?: line.startOfWord()
        startOfRuby = null
        if (start in line.cells.indices) {
            // The marks of a Chinese text within these characters follow them, as they have no ruby.
            val (marks, base) = line.cells.drop(start).partition { it.isInserted && it.style.script != null }
            line.cells.subList(start, line.cells.size).clear()
            line.cells += base
            if (base.isNotEmpty()) line.rubies += start..line.cells.lastIndex to text
            line.cells += marks
        } else {
            // Nothing stands before it, so the brackets are a part of the text.
            "《$text》".forEach { line.cells += Cell(it.toString(), style) }
        }
    }

    private fun annotate(annotation: String) {
        val image = notations.imageOf(annotation)
        when {
            image != null -> line.cells += Cell(UNKNOWN_CHARACTER, style, isInserted = true, image = image)
            annotateTarget(annotation) || isAboutSource(annotation) -> Unit
            annotateRange(annotation) || annotatePlace(annotation) -> Unit
            else -> line.blockAnnotations += annotation
        }
    }

    /** Applies an annotation about the characters before it, which it repeats. */
    private fun annotateTarget(annotation: String): Boolean {
        val parts = TargetAnnotation.parse(annotation)
        for (part in parts.filterNot { isAboutSource(it.text) }) {
            val range = line.rangeOf(notations.plain(part.target))
            if (range == null || !apply(range, part)) {
                onUnknownAnnotation(annotation)
                break
            }
        }
        return parts.isNotEmpty()
    }

    private fun apply(range: IntRange, annotation: TargetAnnotation): Boolean {
        val name = annotation.text
        val beside = textBeside.find(name)
        val heading = headingOf(name)
        val change = styleChangeOf(name)
        when {
            beside != null -> {
                val text = beside.groupValues[1].removeSurrounding("「", "」")
                putBeside(range, notations.plain(text), annotation.isOnLeft, isReading = name.endsWith("ルビ"))
            }

            heading != null -> line.heading = range to heading

            name in acrossLine -> setAcrossLine(range)

            name == "キャプション" -> line.isCaption = true

            change != null -> line.restyle(range, change)

            else -> return false
        }
        return true
    }

    /** Applies an annotation at the start or the end of the characters that it is about. */
    private fun annotateRange(annotation: String): Boolean {
        val isEnd = annotation.endsWith(END)
        val name = annotation.removeSuffix(END).removePrefix("左に")
        val beside = textAtEnd.find(name)
        val heading = headingOf(name)
        when {
            isEnd && beside != null -> {
                val text = notations.plain(beside.groupValues[1])
                val isOnLeft = annotation.startsWith("左に")
                startOfAnnotated?.let {
                    putBeside(it..line.cells.lastIndex, text, isOnLeft, isReading = name.endsWith("ルビ付き"))
                }
                startOfAnnotated = null
            }

            name == "注記付き" || name == "ルビ付き" -> startOfAnnotated = line.cells.size

            heading != null -> if (isEnd) endHeading() else startOfHeading = line.cells.size to heading

            name in acrossLine -> if (isEnd) endAcrossLine() else startAcrossLine = line.cells.size

            name == "キャプション" -> line.isCaption = true

            name == "割り注" || name == "ここから割り注" || name == "ここで割り注" ->
                if (isEnd) close("割り注") else open("割り注") { it.copy(isWarichu = true) }

            isEnd -> return close(name)

            else -> return open(name)
        }
        return true
    }

    /** Applies an annotation about the place where it stands, or about its line. */
    private fun annotatePlace(annotation: String): Boolean {
        val indent = indentOfLine.find(annotation)
        val distance = distanceFromEndOf(annotation)
        val okurigana = okurigana.find(annotation)
        when {
            indent != null -> line.indent = numberOf(indent.groupValues[1])?.toFloat()

            distance != null -> line.tails += line.cells.size to distance

            kaeriten.matches(annotation) -> insert(annotation, ScriptPosition.Subscript)

            okurigana != null -> insert(notations.plain(okurigana.groupValues[1]), ScriptPosition.Superscript)

            // koton would end the line around the note too.
            annotation == "改行" -> line.cells += Cell("　", style, isInserted = true)

            else -> return false
        }
        return true
    }

    private fun insert(text: String, position: ScriptPosition, index: Int = line.cells.size) {
        if (text.isNotEmpty()) line.insert(index, Cell(text, Style(script = position), isInserted = true))
    }

    /**
     * Puts [text] beside characters as their ruby, or after them when they have one already. A long text that is not
     * how they are read becomes a note.
     */
    private fun putBeside(range: IntRange, text: String, isOnLeft: Boolean, isReading: Boolean) {
        if (range.isEmpty()) return
        if (!isReading && text.length > MAX_LENGTH_BESIDE) {
            line.insert(range.last + 1, Cell("", isInserted = true, note = text))
        } else if (line.rubies.none { (other, _) -> other.first <= range.last && range.first <= other.last }) {
            line.rubies += range to text
            line.rubies.sortBy { it.first.first }
        } else {
            insert(text, if (isOnLeft) ScriptPosition.Subscript else ScriptPosition.Superscript, range.last + 1)
        }
    }

    private fun setAcrossLine(range: IntRange) {
        val number = rangesAcrossLine++
        line.restyle(range) { it.copy(acrossLine = number) }
    }

    private fun endAcrossLine() {
        startAcrossLine?.let { setAcrossLine(it until line.cells.size) }
        startAcrossLine = null
    }

    private fun endHeading() {
        startOfHeading?.let { (start, heading) -> line.heading = start until line.cells.size to heading }
        startOfHeading = null
    }

    /** The files have the brackets outside of a note. koton draws those inside of it around both of its lines. */
    private fun encloseWarichu() {
        val cells = line.cells
        val isWarichu = cells.map { it.style.isWarichu }
        for (start in cells.indices.filter { isWarichu[it] && !isWarichu.getOrElse(it - 1) { true } }) {
            val end = (start until cells.size).firstOrNull { !isWarichu[it] } ?: return
            if (cells[start - 1].text + cells[end].text in brackets) {
                line.restyle(start - 1..end) { it.copy(isWarichu = true) }
            }
        }
    }

    private companion object {
        const val END = "終わり"

        /** koton does not divide a ruby, and 8 characters, which this is as long as, fit on a line of large ones. */
        const val MAX_LENGTH_BESIDE = 16
        val acrossLine = setOf("縦中横", "横一列")
        val brackets = setOf("（）", "〔〕", "［］")
        val textBeside = Regex("^(「.*」|ママ)の(?:ルビ|注記|傍記)$")
        val textAtEnd = Regex("^「(.*)」の(?:注記|ルビ)付き$")
        val indentOfLine = Regex("^(?:天から|行頭から)?($NUMBER)字下げ$")
        val kaeriten = Regex("^[一二三四五六七八九十レ上中下甲乙丙丁戊天地人]+$")
        val okurigana = Regex("^（(.*)）$")
    }
}
