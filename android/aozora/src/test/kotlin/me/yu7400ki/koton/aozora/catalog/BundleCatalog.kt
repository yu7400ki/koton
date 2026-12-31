package me.yu7400ki.koton.aozora.catalog

import java.io.File

/**
 * Writes the catalog that comes with the app, for the task `bundleCatalog`.
 *
 * The arguments are the archive with the list, a file with the headers of the response that it came in, and the catalog.
 */
fun main(arguments: Array<String>) {
    val (list, headers, catalog) = arguments.map(::File)
    val values =
        headers.readLines().filter { ": " in it }.associate {
            it.substringBefore(": ").lowercase() to it.substringAfter(": ").trim()
        }
    convertCatalog(
        zip = list.inputStream(),
        etag = values.getValue("etag"),
        lastModified = values.getValue("last-modified"),
        output = catalog.outputStream()
    )
}
