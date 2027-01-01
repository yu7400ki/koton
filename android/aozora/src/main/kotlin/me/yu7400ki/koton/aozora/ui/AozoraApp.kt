package me.yu7400ki.koton.aozora.ui

import android.app.UiModeManager
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandHorizontally
import androidx.compose.animation.expandVertically
import androidx.compose.animation.shrinkHorizontally
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.runtime.rememberDecoratedNavEntries
import androidx.navigation3.runtime.rememberSaveableStateHolderNavEntryDecorator
import androidx.navigation3.ui.NavDisplay
import me.yu7400ki.koton.aozora.AozoraApplication
import me.yu7400ki.koton.aozora.catalog.Genre
import me.yu7400ki.koton.aozora.library.Appearance
import me.yu7400ki.koton.aozora.library.Library
import me.yu7400ki.koton.aozora.library.PageColor
import me.yu7400ki.koton.aozora.library.WorkInfo
import me.yu7400ki.koton.aozora.library.shelfWorks
import me.yu7400ki.koton.aozora.network.TextSource
import me.yu7400ki.koton.aozora.reader.ReaderScreen

@Composable
fun AozoraApp(app: AozoraApplication) {
    val modes = LocalContext.current.getSystemService(UiModeManager::class.java)
    LaunchedEffect(app.settings.appearance) {
        modes.setApplicationNightMode(
            when (app.settings.appearance) {
                Appearance.System -> UiModeManager.MODE_NIGHT_AUTO
                Appearance.Light -> UiModeManager.MODE_NIGHT_NO
                Appearance.Dark -> UiModeManager.MODE_NIGHT_YES
            }
        )
    }
    AppTheme {
        Surface(Modifier.fillMaxSize()) {
            // The first screen depends on the library, which is there after a moment.
            val actions = app.actions
            if (actions == null) SystemBarsAppearance(isSystemInDarkTheme()) else Tabs(app, actions)
        }
    }
}

@Composable
private fun Tabs(app: AozoraApplication, actions: LibraryActions) {
    val library = actions.library
    val navigator =
        rememberNavigator(if (library.shelf.isEmpty() && library.history.isEmpty()) Tab.Discover else Tab.Shelf)
    val wide = LocalWindowInfo.current.containerDpSize.width >= 600.dp
    val hasTabs = navigator.screen.kind.hasTabs
    Row {
        AnimatedVisibility(wide && hasTabs, enter = expandHorizontally(), exit = shrinkHorizontally()) {
            TabRail(navigator)
        }
        Column {
            val insets = WindowInsets.safeDrawing.only(if (wide) WindowInsetsSides.Start else WindowInsetsSides.Bottom)
            Box(Modifier.weight(1f).then(if (hasTabs) Modifier.consumeWindowInsets(insets) else Modifier)) {
                Screens(app, actions, navigator)
                // The screen of a work has the messages above its buttons.
                if (navigator.screen.kind != ScreenKind.Work) {
                    SnackbarHost(
                        actions.messages,
                        Modifier.align(Alignment.BottomCenter).windowInsetsPadding(WindowInsets.safeDrawing)
                    )
                }
            }
            AnimatedVisibility(!wide && hasTabs, enter = expandVertically(), exit = shrinkVertically()) {
                TabBar(navigator)
            }
        }
    }
}

@Composable
private fun TabBar(navigator: Navigator) {
    NavigationBar {
        for (tab in Tab.entries) {
            NavigationBarItem(
                selected = tab == navigator.tab,
                onClick = { navigator.select(tab) },
                icon = { Icon(painterResource(tab.icon), contentDescription = null) },
                label = { Text(tab.label) }
            )
        }
    }
}

@Composable
private fun TabRail(navigator: Navigator) {
    NavigationRail {
        Column(Modifier.verticalScroll(rememberScrollState())) {
            for (tab in Tab.entries) {
                NavigationRailItem(
                    selected = tab == navigator.tab,
                    onClick = { navigator.select(tab) },
                    icon = { Icon(painterResource(tab.icon), contentDescription = null) },
                    label = { Text(tab.label) }
                )
            }
        }
    }
}

/** Shows the screen on top. The screens of all tabs keep their states, such as the places in the lists. */
@Composable
private fun Screens(app: AozoraApplication, actions: LibraryActions, navigator: Navigator) {
    val entries =
        Tab.entries.associateWith { tab ->
            rememberDecoratedNavEntries(
                // The depth tells apart two entries for the same screen.
                backStack = navigator.stack(tab).withIndex().toList(),
                entryDecorators = listOf(rememberSaveableStateHolderNavEntryDecorator())
            ) { entry ->
                NavEntry(entry, contentKey = "$tab/${entry.index}/${entry.value.kind}/${entry.value.id}") {
                    ScreenContent(entry.value, app, actions, navigator)
                }
            }
        }
    SystemBarsAppearance(
        dark =
            if (navigator.screen.kind == ScreenKind.Reader) {
                app.settings.reader.pageColor == PageColor.Black
            } else {
                isSystemInDarkTheme()
            }
    )
    // The shelf is below the other tabs, so the system can show it while the user swipes back to it.
    val shown = if (navigator.tab == Tab.Shelf) listOf(Tab.Shelf) else listOf(Tab.Shelf, navigator.tab)
    NavDisplay(
        entries = shown.flatMap(entries::getValue),
        onBack = navigator::back
    )
}

@Composable
private fun ScreenContent(screen: Screen, app: AozoraApplication, actions: LibraryActions, navigator: Navigator) {
    val library = actions.library
    val catalog = app.catalogs.catalog
    val settings = app.settings
    when (screen.kind) {
        ScreenKind.Shelf -> {
            val works =
                remember(library.records, catalog) {
                    library.shelfWorks { id -> catalog?.work(id)?.let(catalog::nextOf)?.let { WorkInfo(it, catalog) } }
                }
            ShelfScreen(
                works,
                library.hasUnwrittenChanges,
                isUnsaved = { it.source != null && it.id !in actions.saved },
                navigator::open,
                onRead = { app.read(library, it, navigator) },
                onDiscover = { navigator.select(Tab.Discover) }
            )
        }

        ScreenKind.History ->
            HistoryScreen(
                remember(library.records) { library.history },
                catalog,
                actions,
                navigator::open,
                onDiscover = { navigator.select(Tab.Discover) }
            )

        ScreenKind.Settings ->
            SettingsScreen(
                settings,
                catalog,
                app.catalogUpdates,
                library,
                app.texts,
                actions,
                navigator::open,
                navigator::back
            )

        ScreenKind.ReaderSettings ->
            ReaderSettingsScreen(settings.reader, { settings.reader = it }, navigator::back)

        ScreenKind.About -> AboutScreen(navigator::open, navigator::back)

        ScreenKind.Licenses -> LicensesScreen(navigator::open, navigator::back)

        ScreenKind.License -> LicenseScreen(screen.id, navigator::back)

        ScreenKind.Discover -> DiscoverScreen(catalog, settings, actions, navigator::open)

        ScreenKind.Search -> SearchScreen(catalog, settings, actions, navigator::open, navigator::back)

        ScreenKind.People -> PeopleScreen(catalog, screen.id, navigator::open, navigator::back)

        ScreenKind.Person -> PersonScreen(catalog, screen.id, settings, actions, navigator::open, navigator::back)

        ScreenKind.Genre -> GenreScreen(
            catalog,
            Genre.valueOf(screen.id),
            settings,
            actions,
            navigator::open,
            navigator::back
        )

        ScreenKind.NewWorks -> NewWorksScreen(catalog, settings, actions, navigator::open, navigator::back)

        ScreenKind.Series -> SeriesScreen(catalog, screen.id, settings, actions, navigator::open, navigator::back)

        ScreenKind.Work ->
            WorkScreen(
                catalog,
                screen.id,
                library,
                actions,
                app::colophonOf,
                navigator::open,
                onRead = { work, bookmark -> app.read(library, work, navigator, bookmark) },
                navigator::back
            )

        ScreenKind.Reader -> {
            val (workId, bookmarkId) = screen.id.split('/') + ""
            val next = catalog?.work(workId)?.let(catalog::nextOf)?.let { WorkInfo(it, catalog) }
            ReaderScreen(
                workId,
                bookmarkId.toLongOrNull(),
                library,
                app.books,
                settings.reader,
                { settings.reader = it },
                next,
                onReadNext = { if (next != null) app.read(library, next, navigator) },
                navigator::back
            )
        }
    }
}

/** Where the text of the work comes from, or null when the app cannot fetch it. */
private val WorkInfo.source get() = TextSource.of(id, textUpdated, textUrl)

/** Opens the reader for [work], at the place where the user left it or at the bookmark with [bookmarkId]. */
private fun AozoraApplication.read(library: Library, work: WorkInfo, navigator: Navigator, bookmarkId: Long? = null) {
    library.open(work)
    books.close()
    navigator.read(work.id, bookmarkId)
}
