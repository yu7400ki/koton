package me.yu7400ki.koton.aozora.text

import me.yu7400ki.koton.Document
import me.yu7400ki.koton.buildDocument

/**
 * The version of [readBook]. It increases when the same file gives a document with other positions, so an app can tell
 * whether the positions that it has saved belong to the document.
 */
const val BOOK_VERSION = 3

/** What stands before the text of a work. The [subtitle] and the [authors] can be empty. */
class BookTitle(val title: String, val subtitle: String, val authors: String)

/**
 * A work as it is shown, and the lines about its source, which stand after it.
 *
 * @property hasTitle whether the first block of the document is the [BookTitle].
 */
class Book(val document: Document, val colophon: List<String>, val hasTitle: Boolean)

/**
 * Reads a text file of Aozora Bunko.
 *
 * The document starts with [title] and continues after the title, the names of the authors, and the explanation of the
 * notations in the file. Annotations that are not known are left out, and the text around them stays.
 *
 * @param title what is shown before the text, or null for nothing.
 * @param density the number of pixels of the screen for one pixel of an image.
 * @param isContinuous whether the document is shown in one long column instead of pages. The text that the file puts
 * in the middle of a page then stands where it comes.
 * @param isVertical whether the lines of the document are vertical.
 * @param imageSize returns the size of the image with a file name, or null when there is no such image. The document
 * has the description of the image then.
 * @param onUnknownAnnotation receives the text of each annotation that is left out because it is not known, and of each
 * one that the file does not end, such as `ここから罫囲み`.
 */
fun readBook(
    bytes: ByteArray,
    characters: CharacterTables,
    title: BookTitle? = null,
    density: Float = 1f,
    isContinuous: Boolean = false,
    isVertical: Boolean = true,
    imageSize: (String) -> ImageSize? = { null },
    onUnknownAnnotation: (String) -> Unit = {}
): Book {
    val parts = FileParts.of(decodeText(bytes))
    val notations = NotationReader(characters)
    val document =
        buildDocument {
            val writer = BookWriter(this, Images(density, imageSize), isContinuous)
            title?.let { writer.title(it, isVertical) }
            val reader = BlockReader(LineReader(notations, onUnknownAnnotation), writer, onUnknownAnnotation)
            parts.body.forEach(reader::read)
            reader.finish()
        }
    return Book(document, parts.colophon.map(notations::plain), hasTitle = title != null)
}
