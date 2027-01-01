package me.yu7400ki.koton.aozora.library

import android.content.SharedPreferences
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit

/** The colors of the screens around the reader. */
enum class Appearance(val label: String) {
    System("端末に合わせる"),
    Light("ライト"),
    Dark("ダーク")
}

/** The choices of the user, which stay after the app ends. */
class Settings(private val preferences: SharedPreferences) {
    private var modernOnlyState by mutableStateOf(preferences.getBoolean("modernOnly", false))
    private var searchesState by mutableStateOf(
        preferences.getString("searches", "")!!.lines().filter {
            it.isNotEmpty()
        }
    )

    private var appearanceState by mutableStateOf(preferences.choice("appearance", Appearance.System))
    private var readerState by mutableStateOf(preferences.readerSettings())

    var appearance: Appearance
        get() = appearanceState
        set(value) {
            appearanceState = value
            preferences.edit { putString("appearance", value.name) }
        }

    var reader: ReaderSettings
        get() = readerState
        set(value) {
            readerState = value
            preferences.edit { put(value) }
        }

    /** Whether the lists have only the works in modern characters and kana. */
    var modernOnly: Boolean
        get() = modernOnlyState
        set(value) {
            modernOnlyState = value
            preferences.edit { putBoolean("modernOnly", value) }
        }

    /** The last searches, with the latest one first. */
    val searches: List<String> get() = searchesState

    fun addSearch(query: String) {
        searchesState = (listOf(query.trim()) + searchesState).distinct().take(10)
        preferences.edit { putString("searches", searchesState.joinToString("\n")) }
    }
}
