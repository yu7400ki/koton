package me.yu7400ki.koton.aozora.text

import android.content.res.AssetManager
import java.io.Reader

/**
 * The characters of the notations for those that a file in Shift_JIS cannot have. `README.md` states the sources of the
 * tables.
 */
class CharacterTables(jisX0213: Reader, accents: Reader) {
    private val jisX0213 = readTable(jisX0213)
    private val accents = readTable(accents)
    private val longestAccent = this.accents.keys.maxOf { it.length }

    /** Returns the character with a number of JIS X 0213, such as `1-84-77` in the third level of the kanji. */
    fun jisX0213(plane: Int, row: Int, cell: Int): String? = jisX0213["$plane-$row-$cell"]

    /** Returns the notation of a letter with an accent that starts at [index], such as `e'`, and the letter. */
    fun accentAt(text: String, index: Int): Pair<String, String>? = (minOf(longestAccent, text.length - index) downTo 2)
        .map { text.substring(index, index + it) }
        .firstOrNull { it in accents }
        ?.let { it to accents.getValue(it) }

    companion object {
        fun load(assets: AssetManager): CharacterTables = CharacterTables(
            assets.open("characters/jisx0213.tsv").reader(),
            assets.open("characters/accents.tsv").reader()
        )

        private fun readTable(reader: Reader): Map<String, String> = reader.useLines { lines ->
            lines.associate { it.substringBefore('\t') to it.substringAfter('\t') }
        }
    }
}
