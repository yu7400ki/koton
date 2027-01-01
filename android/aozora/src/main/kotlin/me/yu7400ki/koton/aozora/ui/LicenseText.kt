package me.yu7400ki.koton.aozora.ui

private val COPYRIGHT = Regex("copyright (\\(c\\)|©|\\d).*", RegexOption.IGNORE_CASE)
private val ADDRESS = Regex("https?://.*")
private val LIST_ITEM = Regex("(\\(?(\\d+(\\.\\d+)*|[a-z])[.)]|[-*•]) .*")
private val RULE = Regex("[-=]+")

/**
 * Returns the paragraphs of the [text] of a license without the line breaks that only keep its lines short. Headings,
 * notices of copyrights, items of lists, addresses, and rules stay on lines of their own.
 */
fun licenseParagraphs(text: String): List<String> {
    val longest = text.lines().maxOf { it.length }
    return text.split(Regex("\\n\\s*\\n")).map { paragraph ->
        if (isBox(paragraph)) return@map paragraph
        val lines = paragraph.lines().map { it.trim() }
        lines.first() +
            lines.zipWithNext { line, next -> (if (goesOn(line, next, longest)) " " else "\n") + next }.joinToString("")
    }
}

/** Whether [next] goes on with the sentence of [line]. A heading is much shorter than the [longest] line of the text. */
private fun goesOn(line: String, next: String, longest: Int): Boolean = line.length >= longest * 0.6 &&
    listOf(COPYRIGHT, ADDRESS, RULE).none { it.matches(line) } &&
    listOf(COPYRIGHT, ADDRESS, RULE, LIST_ITEM).none { it.matches(next) }

/** Whether the lines of the [paragraph] are between asterisks, which are above each other. */
fun isBox(paragraph: String): Boolean = paragraph.lines().all { it.startsWith('*') && it.endsWith('*') }
