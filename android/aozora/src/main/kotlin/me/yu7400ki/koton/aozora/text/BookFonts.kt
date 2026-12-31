package me.yu7400ki.koton.aozora.text

import android.content.Context
import me.yu7400ki.koton.FontSet
import me.yu7400ki.koton.FontSource

/** The name of the font for headings and bold characters, which the documents of [readBook] use. */
const val BOLD_FONT = "bold"

/**
 * Returns the fonts for the documents of [readBook], with a serif body or a sans serif one.
 *
 * The app comes with the serif font, because the `serif` of some devices has no Japanese characters. The fonts of the
 * device have the characters that it lacks.
 */
fun bookFonts(context: Context, isSerif: Boolean = true): FontSet {
    val sansSerif = FontSource.system("sans-serif")
    return FontSet(
        body = if (isSerif) FontSource.asset(context, "fonts/NotoSerifJP-Regular.otf") else sansSerif,
        fallbacks = listOf(FontSource.system("serif"), sansSerif),
        named = mapOf(BOLD_FONT to FontSource.system("sans-serif", weight = 700))
    )
}
