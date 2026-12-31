package me.yu7400ki.koton.aozora.library

import android.content.SharedPreferences
import kotlin.math.roundToInt
import me.yu7400ki.koton.compose.ReaderMode

val FONT_SIZES = 14..32
private const val FONT_SIZE = 20

/** How much space there is between the lines, or around the text. */
enum class Spacing(val label: String) {
    Narrow("狭い"),
    Standard("標準"),
    Wide("広い")
}

/** The color of the page, which the controls of the reader match. */
enum class PageColor(val label: String) {
    White("白"),
    Sepia("生成り"),
    Black("黒")
}

/**
 * How the reader shows the works.
 *
 * @property fontSize the size of the characters in dp, or null while the user has not chosen one.
 */
data class ReaderSettings(
    val fontSize: Int? = null,
    val mode: ReaderMode = ReaderMode.VerticalPages,
    val lines: Spacing = Spacing.Standard,
    val margins: Spacing = Spacing.Standard,
    val isSerif: Boolean = true,
    val pageColor: PageColor = PageColor.Sepia
) {
    /** Returns the chosen size, or one that fits the [fontScale] of the device. */
    fun fontSizeFor(fontScale: Float): Int = fontSize ?: (FONT_SIZE * fontScale).roundToInt().coerceIn(FONT_SIZES)
}

internal fun SharedPreferences.readerSettings(): ReaderSettings {
    val standard = ReaderSettings()
    return ReaderSettings(
        getInt("fontSize", 0).takeIf { it in FONT_SIZES },
        choice("mode", standard.mode),
        choice("lines", standard.lines),
        choice("margins", standard.margins),
        getBoolean("isSerif", standard.isSerif),
        choice("pageColor", standard.pageColor)
    )
}

internal fun SharedPreferences.Editor.put(settings: ReaderSettings) {
    putInt("fontSize", settings.fontSize ?: 0)
    putString("mode", settings.mode.name)
    putString("lines", settings.lines.name)
    putString("margins", settings.margins.name)
    putBoolean("isSerif", settings.isSerif)
    putString("pageColor", settings.pageColor.name)
}

internal inline fun <reified T : Enum<T>> SharedPreferences.choice(key: String, standard: T): T =
    enumValues<T>().find { it.name == getString(key, null) } ?: standard
