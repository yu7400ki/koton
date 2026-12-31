package me.yu7400ki.koton.aozora.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandHorizontally
import androidx.compose.animation.expandVertically
import androidx.compose.animation.shrinkHorizontally
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import androidx.navigation3.runtime.NavEntry
import androidx.navigation3.runtime.rememberDecoratedNavEntries
import androidx.navigation3.runtime.rememberSaveableStateHolderNavEntryDecorator
import androidx.navigation3.ui.NavDisplay
import me.yu7400ki.koton.aozora.AozoraApplication
import me.yu7400ki.koton.aozora.catalog.Genre
import me.yu7400ki.koton.aozora.library.PageColor
import me.yu7400ki.koton.aozora.library.WorkInfo
import me.yu7400ki.koton.aozora.reader.ReaderScreen

@Composable
fun AozoraApp(app: AozoraApplication) {
    val navigator = rememberNavigator()
    val wide = LocalWindowInfo.current.containerDpSize.width >= 600.dp
    val hasTabs = navigator.screen.kind != ScreenKind.Work && navigator.screen.kind != ScreenKind.Reader
    AppTheme {
        Surface(Modifier.fillMaxSize()) {
            Row {
                AnimatedVisibility(wide && hasTabs, enter = expandHorizontally(), exit = shrinkHorizontally()) {
                    TabRail(navigator)
                }
                Column {
                    val insets = WindowInsets.safeDrawing.only(
                        if (wide) WindowInsetsSides.Start else WindowInsetsSides.Bottom
                    )
                    Screens(
                        app,
                        navigator,
                        Modifier.weight(1f).then(if (hasTabs) Modifier.consumeWindowInsets(insets) else Modifier)
                    )
                    AnimatedVisibility(!wide && hasTabs, enter = expandVertically(), exit = shrinkVertically()) {
                        TabBar(navigator)
                    }
                }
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
private fun Screens(app: AozoraApplication, navigator: Navigator, modifier: Modifier) {
    val entries =
        Tab.entries.associateWith { tab ->
            rememberDecoratedNavEntries(
                // The depth tells apart two entries for the same screen.
                backStack = navigator.stack(tab).withIndex().toList(),
                entryDecorators = listOf(rememberSaveableStateHolderNavEntryDecorator())
            ) { entry ->
                NavEntry(entry, contentKey = "$tab/${entry.index}/${entry.value.kind}/${entry.value.id}") {
                    ScreenContent(entry.value, app, navigator)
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
        modifier = modifier,
        onBack = navigator::back
    )
}

@Composable
private fun ScreenContent(screen: Screen, app: AozoraApplication, navigator: Navigator) {
    val catalog = app.catalogs.catalog
    val settings = app.settings
    when (screen.kind) {
        ScreenKind.Shelf, ScreenKind.History -> EmptyScreen { navigator.select(Tab.Discover) }

        ScreenKind.Discover -> DiscoverScreen(catalog, settings, navigator::open)

        ScreenKind.Search -> SearchScreen(catalog, settings, navigator::open, navigator::back)

        ScreenKind.People -> PeopleScreen(catalog, screen.id, navigator::open, navigator::back)

        ScreenKind.Person -> PersonScreen(catalog, screen.id, settings, navigator::open, navigator::back)

        ScreenKind.Genre -> GenreScreen(catalog, Genre.valueOf(screen.id), settings, navigator::open, navigator::back)

        ScreenKind.NewWorks -> NewWorksScreen(catalog, settings, navigator::open, navigator::back)

        ScreenKind.Series -> SeriesScreen(catalog, screen.id, settings, navigator::open, navigator::back)

        ScreenKind.Work ->
            WorkScreen(
                catalog,
                screen.id,
                app.library,
                navigator::open,
                onRead = { work, bookmark -> app.read(work, navigator, bookmark) },
                navigator::back
            )

        ScreenKind.Reader -> {
            val (workId, bookmarkId) = screen.id.split('/') + ""
            val next = catalog?.work(workId)?.let(catalog::nextOf)?.let { WorkInfo(it, catalog) }
            ReaderScreen(
                workId,
                bookmarkId.toLongOrNull(),
                app.library,
                app.books,
                settings.reader,
                { settings.reader = it },
                next,
                onReadNext = { if (next != null) app.read(next, navigator) },
                navigator::back
            )
        }
    }
}

/** Opens the reader for [work], at the place where the user left it or at the bookmark with [bookmarkId]. */
private fun AozoraApplication.read(work: WorkInfo, navigator: Navigator, bookmarkId: Long? = null) {
    library?.open(work)
    books.close()
    navigator.read(work.id, bookmarkId)
}
