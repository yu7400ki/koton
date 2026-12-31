package me.yu7400ki.koton.aozora.network

import java.io.IOException
import java.io.InputStream
import java.util.zip.ZipInputStream

/**
 * The files in the archive of a work.
 *
 * @property text the text file, which has the annotations of Aozora Bunko.
 */
class WorkFiles private constructor(val text: ByteArray, private val files: Map<String, ByteArray>) {
    /** Returns the file with the name that an annotation gives, or null when the archive lacks it. */
    fun image(name: String): ByteArray? = files[name]

    companion object {
        /**
         * Reads all files into memory.
         *
         * @throws IOException if the archive is damaged, too large, or has no text.
         */
        fun read(archive: InputStream): WorkFiles {
            val files = LinkedHashMap<String, ByteArray>()
            var rest = MAX_CONTENT
            try {
                // No name is invalid in this charset. Those of the images are in ASCII.
                ZipInputStream(archive, Charsets.ISO_8859_1).use { zip ->
                    for (entry in generateSequence(zip::getNextEntry)) {
                        val bytes = zip.readAtMost(rest) ?: throw IOException("The archive is too large.")
                        rest -= bytes.size
                        files.putIfAbsent(entry.name.substringAfterLast('/'), bytes)
                    }
                }
            } catch (e: IllegalArgumentException) {
                // An entry can declare another charset than that of its name.
                throw IOException("The archive has an invalid name.", e)
            }
            val text = files.filterKeys { it.endsWith(".txt", ignoreCase = true) }.values.maxByOrNull { it.size }
            return WorkFiles(text ?: throw IOException("The archive has no text."), files)
        }
    }
}
