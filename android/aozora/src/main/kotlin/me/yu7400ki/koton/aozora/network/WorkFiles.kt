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
            forEachFile(archive) { name, limit ->
                val bytes = readAtMost(limit)
                if (bytes != null) files.putIfAbsent(name, bytes)
                bytes?.size
            }
            val text = files.filterKeys(::isText).values.maxByOrNull { it.size }
            return WorkFiles(text ?: throw IOException("The archive has no text."), files)
        }

        /**
         * Reads the archive without keeping its files in memory.
         *
         * @throws IOException if [read] cannot read the archive.
         */
        fun check(archive: InputStream) {
            var hasText = false
            forEachFile(archive) { name, limit ->
                hasText = hasText || isText(name)
                skip(limit + 1L).toInt().takeIf { it <= limit }
            }
            if (!hasText) throw IOException("The archive has no text.")
        }

        private fun isText(name: String) = name.endsWith(".txt", ignoreCase = true)

        /** Calls [read] with the name and the largest size of each file. It returns the size, or null for a larger one. */
        private fun forEachFile(archive: InputStream, read: ZipInputStream.(String, Int) -> Int?) {
            var rest = MAX_CONTENT
            try {
                // No name is invalid in this charset. Those of the images are in ASCII.
                ZipInputStream(archive, Charsets.ISO_8859_1).use { zip ->
                    for (entry in generateSequence(zip::getNextEntry)) {
                        val name = entry.name.substringAfterLast('/')
                        rest -= zip.read(name, rest) ?: throw IOException("The archive is too large.")
                    }
                }
            } catch (e: IllegalArgumentException) {
                // An entry can declare another charset than that of its name.
                throw IOException("The archive has an invalid name.", e)
            }
        }
    }
}
