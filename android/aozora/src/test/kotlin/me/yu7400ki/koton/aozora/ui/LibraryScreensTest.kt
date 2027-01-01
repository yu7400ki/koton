package me.yu7400ki.koton.aozora.ui

import android.content.Context
import android.net.ConnectivityManager
import android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
import android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isPopup
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.width
import androidx.test.core.app.ActivityScenario
import java.io.InputStream
import java.nio.charset.Charset
import java.nio.file.Files
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.aozora.AozoraApplication
import me.yu7400ki.koton.aozora.MainActivity
import me.yu7400ki.koton.aozora.catalog.ListRow
import me.yu7400ki.koton.aozora.catalog.RYUNOSUKE
import me.yu7400ki.koton.aozora.catalog.SOSEKI
import me.yu7400ki.koton.aozora.catalog.convertedList
import me.yu7400ki.koton.aozora.catalog.listZip
import me.yu7400ki.koton.aozora.library.Appearance
import me.yu7400ki.koton.aozora.library.Library
import me.yu7400ki.koton.aozora.library.Place
import me.yu7400ki.koton.aozora.library.Settings
import me.yu7400ki.koton.aozora.library.TextVersion
import me.yu7400ki.koton.aozora.library.WorkInfo
import me.yu7400ki.koton.aozora.network.FakeAozora
import me.yu7400ki.koton.aozora.network.answer
import me.yu7400ki.koton.aozora.network.answerHalf
import me.yu7400ki.koton.aozora.network.zipOf
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowLooper

private const val TERMS = "この作品は、自作のライセンスで公開されています。"

private val TEXT =
    "作品\r\n作者\r\n\r\n　一つ目の段落である。\r\n　二つ目の段落である。\r\n\r\n底本：「底本」\r\n入力：入力者\r\n\r\n$TERMS\r\n"

private val KOKORO = ListRow("000001", "こころ", "こころ", SOSEKI)
private val CASES =
    listOf("一の話", "二の話").mapIndexed { index, name ->
        ListRow("00001$index", "捕物", "とりもの", RYUNOSUKE, subtitle = "0${index + 1} $name")
    }
private val LICENSED = ListRow("000020", "新しい話", "あたらしいはなし", RYUNOSUKE, isCopyrighted = true)
private val ELSEWHERE = ListRow("000030", "外の話", "そとのはなし", RYUNOSUKE, textUrl = "")
private val EDITIONS =
    listOf(false, true).mapIndexed { index, isCopyrighted ->
        ListRow("00004$index", "草枕", "くさまくら", SOSEKI, isCopyrighted = isCopyrighted)
    }
private const val OLD_PATH = "/cards/000148/files/old_ruby_1.zip"

open class LibraryApplication : AozoraApplication() {
    /** The answer to the requests for the list. There is no newer one unless a test says otherwise. */
    var listStatus = 304
    val aozora = FakeAozora(Files.createTempDirectory("library").toFile())

    override fun openCatalog(): InputStream =
        convertedList(listZip(listOf(KOKORO) + CASES + LICENSED + ELSEWHERE + EDITIONS)).inputStream()

    override fun server(isOnline: () -> Boolean) = aozora.client().also {
        aozora.respond = { arrival ->
            if (arrival.path == OLD_PATH) {
                answer(404)
            } else if ("_ruby" in arrival.path) {
                answer(200, zipOf("text.txt" to TEXT.toByteArray(Charset.forName("windows-31j"))))
            } else {
                answer(listStatus)
            }
        }
    }
}

/** The app at the time before it has read the library. */
class UnreadApplication : LibraryApplication() {
    override fun onCreate() = Unit
}

@OptIn(ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(application = LibraryApplication::class)
class LibraryScreensTest {
    @get:Rule
    val compose = createEmptyComposeRule()

    private val application = RuntimeEnvironment.getApplication() as LibraryApplication
    private lateinit var scenario: ActivityScenario<MainActivity>
    private val library: Library get() = application.library!!

    /** Starts the app with what [build] adds to the library. */
    private fun start(build: Library.() -> Unit = {}) {
        val end = System.currentTimeMillis() + 10_000
        while (application.library == null || application.catalogs.catalog == null) {
            check(System.currentTimeMillis() < end) { "The app reads its files for too long." }
            ShadowLooper.idleMainLooper()
            Thread.sleep(10)
        }
        library.build()
        scenario = ActivityScenario.launch(MainActivity::class.java)
    }

    @After
    fun close() {
        scenario.close()
        application.aozora.close()
    }

    private fun info(row: ListRow): WorkInfo {
        val catalog = application.catalogs.catalog!!
        return WorkInfo(catalog.work(row.id)!!, catalog)
    }

    /** Returns what the library has of a work since before the list got another address for the text. */
    private fun oldInfo(row: ListRow) = info(row).copy(textUrl = "https://www.aozora.gr.jp$OLD_PATH")

    /** Shows the catalog as one that was just fetched. */
    private fun updateCatalog() = compose.runOnUiThread { application.catalogs.replace(application.catalogs.catalog!!) }

    private fun Library.read(row: ListRow, work: WorkInfo = info(row)) {
        open(work)
        saveProgress(row.id, PLACE, length = 12_345)
    }

    private fun waitFor(text: String) = compose.waitUntilAtLeastOneExists(hasText(text, substring = true), 10_000)

    private fun waitWithout(text: String) = compose.waitUntilDoesNotExist(hasText(text, substring = true), 10_000)

    private fun waitForTheTextOf(row: ListRow) = compose.waitUntil(10_000) {
        // The app continues on the main thread after each request.
        compose.waitForIdle()
        row.id in application.texts.saved
    }

    private fun click(text: String) {
        compose.waitUntilAtLeastOneExists(hasText(text), 10_000)
        compose.onNodeWithText(text).performClick()
        compose.waitForIdle()
    }

    private fun clickIcon(name: String) {
        compose.waitUntilAtLeastOneExists(hasContentDescription(name), 10_000)
        compose.onNodeWithContentDescription(name).performClick()
    }

    private fun back() = scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }

    private fun search(query: String) {
        if (application.library?.records?.isNotEmpty() == true) click("さがす")
        click(SEARCH_HINT)
        compose.waitUntilAtLeastOneExists(hasSetTextAction(), 10_000)
        compose.onNode(hasSetTextAction()).performTextReplacement(query)
    }

    /** Opens the work in the results of a search that has [author]. */
    private fun clickResult(author: String) {
        val result = hasText(author) and !hasSetTextAction()
        compose.waitUntilAtLeastOneExists(result, 10_000)
        compose.onNode(result).performClick()
    }

    private fun openSettings(row: String) {
        clickIcon("設定")
        waitFor("外観")
        compose.onNodeWithText(row).performScrollTo()
    }

    @Test
    @Config(application = UnreadApplication::class, qualifiers = "+night")
    fun hasReadableBarsBeforeTheLibraryIsRead() {
        scenario = ActivityScenario.launch(MainActivity::class.java)
        compose.waitForIdle()
        scenario.onActivity {
            val lightBars = APPEARANCE_LIGHT_STATUS_BARS or APPEARANCE_LIGHT_NAVIGATION_BARS
            assertEquals(0, it.window.insetsController!!.systemBarsAppearance and lightBars)
        }
    }

    @Test
    fun startsAtTheShelfOnceSomethingIsThere() {
        start { read(KOKORO) }
        waitFor("続きを読む")
        compose.onNodeWithText(SEARCH_HINT).assertDoesNotExist()
    }

    @Test
    fun putsAWorkOnTheShelfAndSavesItsText() {
        start()
        search("こころ")
        clickIcon("こころを本棚に追加")
        waitForTheTextOf(KOKORO)
        back()
        click("本棚")
        waitFor("未読")
        compose.onNodeWithContentDescription("こころ、夏目漱石").assertExists()
        compose.onNodeWithContentDescription("本文未保存").assertDoesNotExist()
    }

    @Test
    fun marksTheWorksThatStillHaveToBeSaved() {
        application.aozora.isOnline = false
        start {
            addToShelf(info(KOKORO))
            addToShelf(info(ELSEWHERE))
        }
        compose.waitUntilExactlyOneExists(hasContentDescription("本文未保存"), 10_000)
        application.aozora.isOnline = true
        scenario.onActivity { application.refresh() }
        compose.waitUntilDoesNotExist(hasContentDescription("本文未保存"), 10_000)
    }

    @Test
    fun savesATextThatMoved() {
        start { addToShelf(oldInfo(KOKORO)) }
        compose.waitUntil(10_000) {
            compose.waitForIdle()
            application.aozora.arrivals.any { it.path == OLD_PATH }
        }
        compose.onNodeWithContentDescription("本文未保存").assertExists()
        updateCatalog()
        waitForTheTextOf(KOKORO)
    }

    @Test
    fun goesOnWithATextThatMoved() {
        start { read(KOKORO, oldInfo(KOKORO)) }
        waitFor("続きを読む")
        updateCatalog()
        click("続きを読む")
        waitFor("二つ目の段落")
        assertTrue(application.aozora.arrivals.none { it.path == OLD_PATH })
    }

    @Test
    fun savesTheTextOverAnotherNetworkAfterAFailure() {
        start()
        val respond = application.aozora.respond
        application.aozora.respond = { answerHalf(ByteArray(1000)) }
        search("こころ")
        clickIcon("こころを本棚に追加")
        compose.waitUntil(10_000) {
            compose.waitForIdle()
            application.downloads.problem != null
        }
        application.aozora.respond = respond
        val connectivity = application.getSystemService(ConnectivityManager::class.java)
        compose.runOnUiThread {
            for (callback in shadowOf(connectivity).networkCallbacks) {
                callback.onAvailable(connectivity.activeNetwork!!)
            }
        }
        waitForTheTextOf(KOKORO)
    }

    @Test
    fun bringsAWorkBackToTheShelf() {
        start { addToShelf(info(KOKORO)) }
        val before = library.records
        compose.onNodeWithContentDescription("こころ、夏目漱石", substring = true).performClick()
        clickIcon("こころを本棚から削除")
        assertTrue(library.shelf.isEmpty())
        click("元に戻す")
        assertEquals(before, library.records)
    }

    @Test
    fun goesOnWithTheNextWorkOfASeries() {
        start { read(CASES[0]) }
        waitFor("01 一の話")
        compose.runOnUiThread { library.finish(CASES[0].id) }
        waitFor("02 二の話")
        compose.onNodeWithText("読む").assertExists()
        waitWithout("01 一の話")
    }

    @Test
    fun listsOnlyTheSavedWorks() {
        start { addToShelf(info(KOKORO)) }
        waitForTheTextOf(KOKORO)
        search("話 芥川")
        waitFor("新しい話")
        click("保存済み")
        waitWithout("新しい話")
        compose.onNode(hasSetTextAction()).performTextReplacement("こころ")
        waitFor("夏目漱石")
    }

    @Test
    fun removesFromTheHistoryAndBringsBack() {
        start {
            read(KOKORO)
            read(CASES[0])
        }
        click("履歴")
        waitFor("今日")
        clickIcon("こころの操作")
        compose.onNode(hasText("履歴から削除") and hasAnyAncestor(isPopup())).performClick()
        waitWithout("こころ")
        click("元に戻す")
        waitFor("こころ")
        assertEquals(PLACE, library.records[KOKORO.id]?.place)

        click("本棚")
        openSettings("すべて削除")
        click("すべて削除")
        assertTrue(library.history.isEmpty())
        click("元に戻す")
        assertEquals(2, library.history.size)
    }

    @Test
    fun bringsTheHistoryBackAfterARotation() {
        start { read(KOKORO) }
        openSettings("すべて削除")
        click("すべて削除")
        assertTrue(library.history.isEmpty())
        scenario.recreate()
        click("元に戻す")
        assertEquals(1, library.history.size)
    }

    @Test
    fun marksTheWorksUnderCopyrightInTheHistory() {
        start {
            read(KOKORO)
            read(LICENSED)
        }
        click("履歴")
        compose.waitUntilExactlyOneExists(hasText("著作権あり"), 10_000)
        compose.onNode(hasText("新しい話") and hasText("著作権あり")).assertExists()
    }

    @Test
    fun marksTheEditionsUnderCopyright() {
        start { addToShelf(info(EDITIONS[0])) }
        clickIcon("草枕、夏目漱石")
        waitFor("同じ題名の作品")
        compose.onNodeWithText("著作権あり").assertExists()
    }

    @Test
    @Config(qualifiers = "ja-w840dp-h600dp-land")
    fun limitsTheWidthOfTheLargeCard() {
        start { read(KOKORO) }
        waitFor("続きを読む")
        val card = compose.onNode(hasText("こころ") and hasClickAction()).getBoundsInRoot()
        assertEquals(600f, card.width.value, 1f)
    }

    @Test
    @Config(qualifiers = "ja-w320dp-h640dp", fontScale = 2f)
    fun keepsTheButtonOfTheLargeCardOnOneLine() {
        start { read(KOKORO) }
        waitFor("続きを読む")
        val layouts = ArrayList<TextLayoutResult>()
        compose.onNodeWithText("続きを読む", useUnmergedTree = true)
            .performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(layouts) }
        assertEquals(1, layouts.single().lineCount)
    }

    @Test
    fun opensAWorkThatLeftTheCatalog() {
        start {
            val gone = info(KOKORO).copy(id = "999999", title = "消えた話")
            addToShelf(gone)
            open(gone)
        }
        compose.onNode(hasContentDescription("消えた話、夏目漱石") or hasText("消えた話")).performClick()
        waitFor("図書カード")
        waitFor("夏目漱石")
        click("読む")
        waitFor("一つ目の段落")
    }

    @Test
    fun opensABookmarkOfAWorkWhoseTextWasDeleted() {
        start {
            read(KOKORO)
            addBookmark(KOKORO.id, PLACE, "二つ目の段落である。")
        }
        search("こころ")
        clickResult("夏目漱石")
        click("しおり")
        val name = hasClickAction() and hasContentDescription("二つ目の段落である。、50%・", substring = true)
        compose.waitUntil(10_000) { compose.onAllNodes(name, useUnmergedTree = true).fetchSemanticsNodes().size == 1 }
        click("二つ目の段落である。")
        waitFor("二つ目の段落")
    }

    @Test
    fun showsTheTermsOfAWorkOnceItsTextIsSaved() {
        start()
        search("新しい話")
        clickResult("芥川竜之介")
        waitFor("著作権あり")
        compose.onNodeWithText("利用条件").assertDoesNotExist()
        clickIcon("新しい話を本棚に追加")
        waitFor("利用条件")
        compose.onNode(hasScrollToNodeAction()).performScrollToNode(hasText(TERMS, substring = true))
    }

    @Test
    fun showsTheFailureOfARequestedUpdate() {
        start { addToShelf(info(KOKORO)) }
        openSettings("更新を確認")
        waitFor("2026年8月22日")
        compose.onNodeWithText("作品一覧を更新できませんでした").assertDoesNotExist()
        val place = compose.onNodeWithText("更新を確認").getBoundsInRoot()
        application.listStatus = 503
        click("更新を確認")
        waitFor("作品一覧を更新できませんでした")
        assertEquals(place, compose.onNodeWithText("更新を確認").getBoundsInRoot())
    }

    @Test
    fun keepsTheAppearance() {
        start { addToShelf(info(KOKORO)) }
        openSettings("ダーク")
        click("ダーク")
        compose.onNodeWithText("ダーク").assertIsSelected()
        val preferences = application.getSharedPreferences("settings", Context.MODE_PRIVATE)
        assertEquals(Appearance.Dark, Settings(preferences).appearance)
    }

    /** Returns whether a screen reader gets [name] from the row itself, without the texts in it. */
    private fun hasRow(name: String) = compose
        .onAllNodes(hasClickAction() and hasContentDescription(name), useUnmergedTree = true)
        .fetchSemanticsNodes()
        .isNotEmpty()

    @Test
    fun namesAWorkOnTheShelfWhoseTitleIsBelowTheScreen() {
        start {
            for (number in 10..40) {
                val work = info(KOKORO).copy(id = "$number", title = "作品$number", textUrl = "")
                open(work)
                addToShelf(work)
                saveProgress(work.id, PLACE, length = 12_345)
                // The work in the middle of the shelf depends on the times.
                Thread.sleep(2)
            }
        }
        val grid = compose.onNode(hasScrollToNodeAction())
        grid.performScrollToNode(hasText("作品25"))
        // The cover before the title has the same text.
        val title = compose.onAllNodes(hasText("作品25"), useUnmergedTree = true).onLast()
        val row = compose.onNode(hasContentDescription("作品25、夏目漱石、50%"))
        repeat(50) {
            if (title.fetchSemanticsNode().boundsInRoot.height > 0f) {
                grid.performSemanticsAction(SemanticsActions.ScrollBy) { it(0f, -20f) }
                compose.waitForIdle()
            }
        }
        assertEquals(0f, title.fetchSemanticsNode().boundsInRoot.height)
        row.assertIsDisplayed()
    }

    @Test
    fun namesTheRowsWithAllOfTheirTexts() {
        start {
            read(KOKORO)
            read(LICENSED)
        }
        waitFor("続きを読む")
        click("履歴")
        waitFor("今日")
        assertTrue(hasRow("こころ、夏目漱石、50%"))
        assertTrue(hasRow("新しい話、芥川竜之介、著作権あり、50%"))
        search("外の話")
        waitFor("外の話")
        compose.waitUntil(10_000) { hasRow("外の話、芥川竜之介、本文をブラウザで開く") }
    }

    @Test
    fun turnsOffWhatTheReaderDoesByItself() {
        start { addToShelf(info(KOKORO)) }
        openSettings("読書中はスリープしない")
        turnOff("読書中はスリープしない")
        click("本文の表示")
        waitFor("書体")
        turnOff("2 本指で文字の大きさを変更")
        val reader = Settings(application.getSharedPreferences("settings", Context.MODE_PRIVATE)).reader
        assertEquals(listOf(false, false), listOf(reader.keepsScreenOn, reader.pinchesFontSize))
    }

    private fun turnOff(row: String) {
        compose.onNodeWithText(row).performScrollTo().assertIsOn().performClick()
        compose.onNodeWithText(row).assertIsOff()
    }

    @Test
    fun showsTheLicenseOfTheSelectedPart() {
        start { addToShelf(info(KOKORO)) }
        openSettings(APP_NAME)
        click(APP_NAME)
        click("オープンソースライセンス")
        waitFor("AndroidX Compose Foundation")
        // The address is only on the screen with the license.
        compose.onNodeWithText("earthian", substring = true).assertDoesNotExist()
        compose.onNode(hasScrollToNodeAction()).performScrollToNode(hasText("JIS X 0213 の表"))
        click("JIS X 0213 の表")
        waitFor("earthian")
    }

    private companion object {
        val PLACE = Place(TextPosition(1, 0), TextVersion("2020-01-01", 1), "　二つ目の段落である。", 0.5)
    }
}
