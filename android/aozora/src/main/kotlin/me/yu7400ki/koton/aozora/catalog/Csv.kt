package me.yu7400ki.koton.aozora.catalog

import java.io.Reader

/** Returns the rows of the CSV of this reader, whose fields can be in quotation marks. */
fun Reader.csvRows(): Sequence<List<String>> = sequence {
    var row = ArrayList<String>()
    val field = StringBuilder()
    var quoted = false
    var previous = -1
    while (true) {
        val code = read()
        if (code == -1) break
        val character = code.toChar()
        if (quoted) {
            if (character == '"') quoted = false else field.append(character)
        } else {
            when (character) {
                '"' -> {
                    // Two quotation marks within a field stand for one.
                    if (previous == '"'.code) field.append('"')
                    quoted = true
                }

                ',', '\n' -> {
                    row.add(field.toString())
                    field.clear()
                    if (character == '\n') {
                        yield(row)
                        row = ArrayList(row.size)
                    }
                }

                '\r' -> Unit

                else -> field.append(character)
            }
        }
        previous = code
    }
    if (row.isNotEmpty() || field.isNotEmpty()) yield(row + field.toString())
}
