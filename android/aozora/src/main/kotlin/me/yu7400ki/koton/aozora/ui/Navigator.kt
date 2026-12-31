package me.yu7400ki.koton.aozora.ui

import androidx.annotation.DrawableRes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import me.yu7400ki.koton.aozora.R

/** The kinds of the screens. The comments say what the [Screen.id] of each is. */
enum class ScreenKind(val hasTabs: Boolean = true) {
    Shelf,
    History,
    Discover,
    Search,

    /** The kana whose people are at the top of the list. */
    People,

    /** The ID of the person. */
    Person,

    /** The name of the genre. */
    Genre,
    NewWorks,

    /** The title of the series. */
    Series,

    /** The ID of the work. */
    Work(hasTabs = false),

    /** The ID of the work, and that of a bookmark after a `/` if the reader starts there. */
    Reader(hasTabs = false),
    Settings(hasTabs = false),
    ReaderSettings(hasTabs = false),
    About(hasTabs = false),

    Licenses(hasTabs = false),

    /** The name of the [License]. */
    License(hasTabs = false)
}

/** A screen of the [kind] that shows what [id] stands for. */
data class Screen(val kind: ScreenKind, val id: String = "")

enum class Tab(val label: String, @param:DrawableRes val icon: Int, val root: Screen) {
    Shelf("本棚", R.drawable.icon_shelf, Screen(ScreenKind.Shelf)),
    History("履歴", R.drawable.icon_history, Screen(ScreenKind.History)),
    Discover("さがす", R.drawable.icon_discover, Screen(ScreenKind.Discover))
}

/** The selected tab, and the screens that are open in each tab. */
class Navigator(tab: Tab, stacks: List<List<Screen>> = Tab.entries.map { listOf(it.root) }) {
    var tab by mutableStateOf(tab)
        private set
    private val stacks = stacks.map { mutableStateListOf<Screen>().apply { addAll(it) } }

    val screen get() = stack(tab).last()

    fun stack(tab: Tab): List<Screen> = stacks[tab.ordinal]

    fun open(screen: Screen) {
        // A second tap on a row arrives while its screen already comes in.
        if (screen != this.screen) stacks[tab.ordinal].add(screen)
    }

    /**
     * Opens the reader above the screen of the work, or above that of the work whose reader is open. The way back from
     * the reader always leads to the work.
     */
    fun read(workId: String, bookmarkId: Long? = null) {
        val stack = stacks[tab.ordinal]
        if (screen.kind == ScreenKind.Reader) {
            stack.removeAt(stack.lastIndex)
            if (screen.kind == ScreenKind.Work) stack.removeAt(stack.lastIndex)
        }
        open(Screen(ScreenKind.Work, workId))
        open(Screen(ScreenKind.Reader, listOfNotNull(workId, bookmarkId).joinToString("/")))
    }

    /** Selects [tab], or returns to its first screen if it is selected. */
    fun select(tab: Tab) {
        if (tab == this.tab) stacks[tab.ordinal].removeRange(1, stack(tab).size) else this.tab = tab
    }

    /** Closes the screen, or returns to the shelf from the first screen of another tab. */
    fun back() {
        if (stack(tab).size > 1) stacks[tab.ordinal].removeAt(stack(tab).lastIndex) else tab = Tab.Shelf
    }

    companion object {
        val Saver =
            listSaver<Navigator, String>(
                save = { navigator ->
                    listOf(navigator.tab.name) +
                        navigator.stacks.map { stack -> stack.joinToString("\n") { "${it.kind}/${it.id}" } }
                },
                restore = { values ->
                    Navigator(
                        tab = Tab.valueOf(values[0]),
                        stacks =
                            values.drop(1).map { stack ->
                                stack.lines().map {
                                    Screen(ScreenKind.valueOf(it.substringBefore('/')), it.substringAfter('/'))
                                }
                            }
                    )
                }
            )
    }
}

/** Returns the saved navigator, or a new one that starts at [tab]. */
@Composable
fun rememberNavigator(tab: Tab): Navigator = rememberSaveable(saver = Navigator.Saver) { Navigator(tab) }
