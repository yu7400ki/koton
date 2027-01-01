package me.yu7400ki.koton.aozora.reader

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Color
import android.provider.Settings.System
import android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
import android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.click as tapAt
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeUp
import androidx.lifecycle.Lifecycle
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.InputStream
import java.nio.charset.Charset
import java.nio.file.Files
import java.time.LocalTime
import java.util.concurrent.CountDownLatch
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import me.yu7400ki.koton.aozora.AozoraApplication
import me.yu7400ki.koton.aozora.MainActivity
import me.yu7400ki.koton.aozora.catalog.ListRow
import me.yu7400ki.koton.aozora.catalog.SOSEKI
import me.yu7400ki.koton.aozora.catalog.convertedList
import me.yu7400ki.koton.aozora.catalog.listZip
import me.yu7400ki.koton.aozora.library.Library
import me.yu7400ki.koton.aozora.library.PageColor
import me.yu7400ki.koton.aozora.library.Record
import me.yu7400ki.koton.aozora.library.Settings
import me.yu7400ki.koton.aozora.network.FakeAozora
import me.yu7400ki.koton.aozora.network.Folder
import me.yu7400ki.koton.aozora.network.Server
import me.yu7400ki.koton.aozora.network.answer
import me.yu7400ki.koton.aozora.network.zipOf
import me.yu7400ki.koton.aozora.ui.SEARCH_HINT
import me.yu7400ki.koton.aozora.ui.percentOf
import me.yu7400ki.koton.compose.ReaderMode
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

private const val LONG_ID = "000001"
private const val SHORT_ID = "000002"
private const val SECOND_ID = "000003"
private const val LONG = "長い話"
private const val SHORT = "短い話"
private const val SECOND = "短い話の続き"

private fun work(title: String, body: String): String = "$title\r\n作者\r\n\r\n$body\r\n\r\n底本：「$title の底本」\r\n入力：入力者\r\n"

/** Paragraphs that each say their number, below two headings. */
private val longText =
    work(
        LONG,
        (1..120).joinToString("\r\n") {
            val heading = mapOf(1 to "はじめの章", 60 to "あとの章")[it]
            val paragraph = "　第${it}段落の文はここから始まる。その次の文は、少し長く書いてあるので、何行かに渡って続くことになる。"
            if (heading == null) paragraph else "$heading［＃「$heading」は大見出し］\r\n$paragraph"
        }
    )

private val shortText = work(SHORT, "　これは短い話である。\r\n［＃挿絵（fig1.png、横100×縦80）入る］\r\n　すぐに終わる。")

class ReaderApplication : AozoraApplication() {
    val aozora = FakeAozora(Files.createTempDirectory("reader").toFile())
    val files =
        mutableMapOf(
            LONG_ID to longText,
            SHORT_ID to shortText,
            SECOND_ID to work(SECOND, "　続きの話である。")
        )

    override fun openCatalog(): InputStream {
        val rows =
            listOf(
                ListRow(LONG_ID, LONG, "ながい", SOSEKI),
                ListRow(SHORT_ID, "連作", "れんさく", SOSEKI, subtitle = "01 $SHORT"),
                ListRow(SECOND_ID, "連作", "れんさく", SOSEKI, subtitle = "02 $SECOND")
            )
        return convertedList(listZip(rows)).inputStream()
    }

    override fun server(isOnline: () -> Boolean): Server {
        aozora.respond = { arrival ->
            val text = files.entries.find { (id, _) -> "/${id}_ruby" in arrival.path }?.value
            if (text == null) {
                answer(404)
            } else {
                answer(
                    200,
                    zipOf("text.txt" to text.toByteArray(Charset.forName("windows-31j")), "fig1.png" to image())
                )
            }
        }
        return aozora.client()
    }

    private fun image(): ByteArray = ByteArrayOutputStream().also {
        val bitmap = Bitmap.createBitmap(100, 80, Bitmap.Config.ARGB_8888)
        bitmap.eraseColor(Color.RED)
        bitmap.compress(Bitmap.CompressFormat.PNG, 100, it)
    }.toByteArray()
}

@OptIn(ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(application = ReaderApplication::class)
class ReaderScreenTest {
    @get:Rule
    val compose = createAndroidComposeRule<MainActivity>()

    private val application get() = compose.activity.application as ReaderApplication
    private val library: Library get() = application.library!!

    @After
    fun closeServer() = application.aozora.close()

    private fun record(id: String): Record? = library.records[id]

    private fun waitFor(text: String) = compose.waitUntilAtLeastOneExists(hasText(text, substring = true), 10_000)

    private fun waitUntil(condition: () -> Boolean) = compose.waitUntil(10_000) {
        // Without this, the app does not see what the test has changed.
        compose.waitForIdle()
        condition()
    }

    private fun click(text: String) {
        compose.waitUntilAtLeastOneExists(hasText(text), 10_000)
        compose.onAllNodes(hasText(text)).onFirst().performClick()
    }

    private fun clickIcon(name: String) {
        compose.waitUntilAtLeastOneExists(hasContentDescription(name), 10_000)
        compose.onNodeWithContentDescription(name).performClick()
    }

    /** Opens the work, whose row has [text], from the search. */
    private fun openWork(query: String, text: String = query) {
        click(SEARCH_HINT)
        compose.waitUntilAtLeastOneExists(hasSetTextAction(), 10_000)
        compose.onNode(hasSetTextAction()).performTextReplacement(query)
        val row = hasText(text) and !hasSetTextAction()
        compose.waitUntilAtLeastOneExists(row, 10_000)
        compose.onAllNodes(row).onFirst().performClick()
    }

    private fun openLong() {
        openWork("ながい", LONG)
        waitFor("底本")
        click("読む")
        waitFor("第1段落")
    }

    /** Taps the page at [fraction] of its width. Vertical text goes on at the left. */
    private fun tap(fraction: Float) {
        compose.onRoot().performTouchInput { tapAt(percentOffset(fraction, 0.5f)) }
        compose.waitForIdle()
    }

    private fun turn(count: Int = 1) = repeat(count) {
        val before = record(LONG_ID)?.place
        tap(0.05f)
        waitUntil { record(LONG_ID)?.place != before }
    }

    private fun showControls() {
        tap(0.5f)
        compose.waitUntilAtLeastOneExists(hasText("表示"), 10_000)
    }

    private fun back() = compose.runOnUiThread { compose.activity.onBackPressedDispatcher.onBackPressed() }

    /** The numbers of the paragraphs whose starts are on the screen. */
    private fun shownNumbers(): List<Int> {
        val texts =
            compose
                .onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.Text))
                .fetchSemanticsNodes()
                .flatMap { it.config.getOrNull(SemanticsProperties.Text).orEmpty() }
        return texts.mapNotNull { text -> Regex("第(\\d+)段落").find(text.text)?.groupValues?.get(1)?.toInt() }
    }

    /** Whether the lines of the paragraphs on the screen are horizontal. */
    private fun isHorizontal(): Boolean? {
        val nodes = compose.onAllNodes(hasText("段落の文", substring = true)).fetchSemanticsNodes()
        return nodes.maxByOrNull { it.size.width * it.size.height }?.size?.let { it.width > it.height }
    }

    @Test
    fun keepsThePlaceForTheNextReading() {
        openLong()
        assertNull(record(LONG_ID)?.place)
        turn(3)
        val place = record(LONG_ID)!!.place!!
        assertTrue(place.position.block > 0)

        compose.activityRule.scenario.recreate()
        waitFor("段落")
        compose.waitForIdle()
        assertEquals(place, record(LONG_ID)!!.place)

        back()
        waitFor("${(place.fraction * 100).toInt()}%")
        click("続きを読む")
        waitFor("段落")
        compose.waitForIdle()
        assertEquals(place, record(LONG_ID)!!.place)
        turn()
        assertTrue(record(LONG_ID)!!.place!!.position > place.position)
    }

    @Test
    fun startsAtTheSamePlaceInEachMode() {
        openLong()
        turn(4)
        val place = record(LONG_ID)!!.place!!
        val number = shownNumbers().first()
        val modes = listOf(ReaderMode.HorizontalPages, ReaderMode.HorizontalScroll).flatMap {
            listOf(it, ReaderMode.VerticalPages)
        }
        for (mode in modes) {
            application.settings.reader = application.settings.reader.copy(mode = mode)
            waitUntil { isHorizontal() == (mode != ReaderMode.VerticalPages) }
            compose.waitForIdle()
            val shown = shownNumbers()
            assertTrue("$mode: $number in $shown", shown.first() - 1 <= number && number <= shown.last())
            assertEquals(place, record(LONG_ID)!!.place)
        }
    }

    @Test
    fun keepsThePlaceOfAScrollThatHasNotEnded() {
        application.settings.reader = application.settings.reader.copy(mode = ReaderMode.HorizontalScroll)
        openLong()
        compose.waitForIdle()
        compose.mainClock.autoAdvance = false
        compose.onRoot().performTouchInput { swipeUp(durationMillis = 100) }
        compose.mainClock.advanceTimeBy(50)
        assertNull(record(LONG_ID)!!.place)
        // The system can end the app any time after this.
        compose.activityRule.scenario.moveToState(Lifecycle.State.STARTED)
        assertTrue(record(LONG_ID)!!.place!!.position.block > 1)
    }

    @Test
    fun keepsThePlaceOfAScrollThatIsLaidOutAgain() {
        application.settings.reader = application.settings.reader.copy(mode = ReaderMode.HorizontalScroll)
        openLong()
        compose.waitForIdle()
        // The finger stays on the screen, so the scroll does not end before the new layout.
        compose.onRoot().performTouchInput {
            down(center)
            moveBy(Offset(0f, -height * 0.4f))
        }
        compose.waitForIdle()
        assertNull(record(LONG_ID)!!.place)
        application.settings.reader = application.settings.reader.copy(fontSize = 30)
        waitUntil { record(LONG_ID)!!.place != null }
        assertTrue(record(LONG_ID)!!.place!!.position.block > 1)
    }

    @Test
    fun keepsThePlaceOfAScrollFromABookmarkThatIsLaidOutAgain() {
        application.settings.reader = application.settings.reader.copy(mode = ReaderMode.HorizontalScroll)
        openLong()
        showControls()
        clickIcon("しおりを挟む")
        click("しおり")
        val excerpt = library.bookmarksOf(LONG_ID).single().excerpt
        compose.onNode(hasText(excerpt) and hasAnyAncestor(isDialog())).performClick()
        compose.waitUntilExactlyOneExists(isRoot(), 10_000)
        compose.onRoot().performTouchInput {
            down(center)
            moveBy(Offset(0f, -height * 0.4f))
        }
        compose.waitForIdle()
        assertNull(record(LONG_ID)!!.place)
        application.settings.reader = application.settings.reader.copy(fontSize = 30)
        waitUntil { record(LONG_ID)!!.place != null }
        assertTrue(record(LONG_ID)!!.place!!.position.block > 1)
    }

    @Test
    fun showsTheSameReadPartAsTheOtherScreens() {
        application.settings.reader = application.settings.reader.copy(mode = ReaderMode.HorizontalScroll)
        openLong()
        showControls()
        val slider = compose.onNode(
            hasContentDescription("読んだ割合") and SemanticsMatcher.keyIsDefined(SemanticsActions.SetProgress)
        )
        slider.performSemanticsAction(SemanticsActions.SetProgress) { it(40f) }
        waitUntil { record(LONG_ID)!!.place != null }
        compose.waitForIdle()
        val part = slider.fetchSemanticsNode().config[SemanticsProperties.StateDescription]
        assertEquals(percentOf(record(LONG_ID)!!.place!!), part)
    }

    @Test
    @Config(qualifiers = "w800dp-h400dp-land")
    fun opensSheetsBesideTheTextOfALowScreen() {
        openLong()
        for (name in listOf("目次", "表示")) {
            showControls()
            click(name)
            clickIcon("シートを閉じる")
            compose.waitUntilDoesNotExist(hasContentDescription("シートを閉じる"), 10_000)
            compose.onAllNodes(isDialog()).assertCountEquals(0)
            tap(0.5f)
        }
    }

    /** Waits until the icons in the bars of the system are those for a light screen, or for a dark one. */
    private fun waitForBars(areLight: Boolean) {
        val light = APPEARANCE_LIGHT_STATUS_BARS or APPEARANCE_LIGHT_NAVIGATION_BARS
        waitUntil {
            val appearance = compose.activity.window.insetsController!!.systemBarsAppearance
            appearance and light == if (areLight) light else 0
        }
    }

    // The way in which the activity sets the bars differs between these versions.
    @Test
    @Config(sdk = [31, 36], qualifiers = "+night")
    fun setsTheBarsOfTheSystemForADarkAppAgain() {
        openLong()
        waitForBars(areLight = true)
        back()
        waitFor("底本")
        waitForBars(areLight = false)

        RuntimeEnvironment.setQualifiers("+notnight")
        compose.runOnUiThread {
            compose.activity.window.decorView
                .dispatchConfigurationChanged(compose.activity.resources.configuration)
        }
        waitForBars(areLight = true)
    }

    @Test
    @Config(sdk = [31, 36])
    fun setsTheBarsOfTheSystemForALightAppAgain() {
        application.settings.reader = application.settings.reader.copy(pageColor = PageColor.Black)
        openLong()
        waitForBars(areLight = false)
        back()
        waitFor("底本")
        waitForBars(areLight = true)
    }

    @Test
    @Config(qualifiers = "en-rUS")
    fun showsTheTimeAsTheDeviceDoes() {
        val time = LocalTime.of(18, 5)
        assertEquals("6:05", compose.activity.formatted(time))
        System.putString(application.contentResolver, System.TIME_12_24, "24")
        assertEquals("18:05", compose.activity.formatted(time))
    }

    @Test
    fun finishesTheWorkBehindItsLastPage() {
        openLong()
        showControls()
        val slider = compose.onNode(
            hasContentDescription("ページ") and SemanticsMatcher.keyIsDefined(SemanticsActions.SetProgress)
        )
        slider.performSemanticsAction(SemanticsActions.SetProgress) { it(1_000f) }
        waitFor("第120段落")
        assertEquals(false, record(LONG_ID)!!.isFinished)
        compose.waitForIdle()
        tap(0.05f)
        waitFor("読み終えました")
        waitUntil { record(LONG_ID)!!.isFinished }
    }

    @Test
    fun leadsToTheHeadings() {
        openLong()
        showControls()
        click("目次")
        click("あとの章")
        waitUntil { record(LONG_ID)?.place != null }
        waitFor("第60段落")
    }

    @Test
    fun hasNoContentsWithoutHeadings() {
        openWork("連作")
        click("01 $SHORT")
        waitFor("底本")
        click("読む")
        waitFor("短い話である")
        showControls()
        compose.onNodeWithText("目次").assertDoesNotExist()
        compose.onNodeWithText("しおり").assertDoesNotExist()
    }

    @Test
    fun showsAFoundPlace() {
        openLong()
        showControls()
        click("本文を検索")
        compose.waitUntilAtLeastOneExists(hasSetTextAction(), 10_000)
        compose.onNode(hasSetTextAction()).performTextReplacement("第80段落")
        waitFor("1 件")
        compose.onAllNodes(hasText("第80段落の文", substring = true)).onFirst().performClick()
        compose.waitUntilDoesNotExist(hasSetTextAction(), 10_000)
        waitFor("第80段落")
        compose.waitForIdle()
        assertNull(record(LONG_ID)!!.place)
        turn()
        assertTrue(record(LONG_ID)!!.place!!.position.block > 80)
    }

    @Test
    fun aBookmarkLeavesTheReadPlace() {
        openLong()
        turn(2)
        showControls()
        clickIcon("しおりを挟む")
        val bookmark = library.bookmarksOf(LONG_ID).single()
        assertEquals(record(LONG_ID)!!.place!!.position, bookmark.place.position)
        compose.onNodeWithContentDescription("しおりを外す").assertExists()
        tap(0.5f)
        turn(3)
        val place = record(LONG_ID)!!.place!!

        showControls()
        click("しおり")
        click(bookmark.excerpt)
        compose.waitUntilDoesNotExist(hasText("表示"), 10_000)
        compose.waitForIdle()
        assertEquals(place, record(LONG_ID)!!.place)
        back()
        waitFor("続きを読む")
        assertEquals(place, record(LONG_ID)!!.place)

        // The screen of the work has the same list.
        click("しおり")
        click(bookmark.excerpt)
        waitFor("段落")
        compose.waitForIdle()
        assertEquals(place, record(LONG_ID)!!.place)
        tap(0.05f)
        waitUntil { record(LONG_ID)!!.place != place }
        assertTrue(record(LONG_ID)!!.place!!.position < place.position)
    }

    @Test
    fun removesAndRestoresAllBookmarksOfThePage() {
        application.settings.reader = application.settings.reader.copy(fontSize = 32)
        openLong()
        showControls()
        clickIcon("しおりを挟む")
        tap(0.5f)
        turn()
        showControls()
        clickIcon("しおりを挟む")
        val two = library.bookmarksOf(LONG_ID)
        assertEquals(2, two.size)
        application.settings.reader = application.settings.reader.copy(fontSize = 14)
        // The new page has the text of both.
        waitFor("第10段落")
        compose.waitForIdle()

        clickIcon("しおりを外す")
        waitUntil { library.bookmarksOf(LONG_ID).isEmpty() }
        clickIcon("しおりを挟む")
        assertEquals(two, library.bookmarksOf(LONG_ID))
    }

    @Test
    fun bringsBackABookmarkOfTheList() {
        openLong()
        showControls()
        clickIcon("しおりを挟む")
        val bookmark = library.bookmarksOf(LONG_ID).single()
        click("しおり")
        compose.waitUntilAtLeastOneExists(hasText("元に戻す") or hasText(bookmark.excerpt), 10_000)
        compose.onNode(hasContentDescription("しおりを外す") and hasAnyAncestor(isDialog())).performClick()
        assertEquals(0, library.bookmarksOf(LONG_ID).size)
        waitFor("元に戻す")
        compose.activityRule.scenario.recreate()
        click("元に戻す")
        assertEquals(listOf(bookmark), library.bookmarksOf(LONG_ID))
    }

    @Test
    fun goesOnWithTheNextWorkOfTheSeries() {
        openWork("連作")
        click("01 $SHORT")
        waitFor("底本")
        click("読む")
        waitFor("短い話である")
        waitUntil { record(SHORT_ID)?.isFinished == true }
        tap(0.05f)
        waitFor("読み終えました")
        waitFor("短い話 の底本")
        // The buttons take no tap that was for the page.
        compose.mainClock.advanceTimeBy(1_000)
        compose.onNodeWithText("次の作品を読む").performScrollTo().performClick()
        waitFor("続きの話である")
        back()
        waitFor("02 $SECOND")
        waitFor("最初から読む")
    }

    @Test
    fun triesAgainWithoutTheNetwork() {
        application.aozora.isOnline = false
        openWork("ながい", LONG)
        waitFor("底本")
        click("読む")
        waitFor("オフラインです")
        application.aozora.isOnline = true
        click("本文を再読み込み")
        waitFor("第1段落")
        application.aozora.isOnline = false
        back()
        click("読む")
        waitFor("第1段落")
    }

    @Test
    fun showsTheSavedTextAndFetchesTheNewerOneForTheNextTime() {
        val old = longText.replace("第1段落", "古い第1段落")
        val folder = Folder(File(application.noBackupFilesDir, "texts"))
        folder.write("$LONG_ID-2019-01-01.zip", zipOf("text.txt" to old.toByteArray(Charset.forName("windows-31j"))))
        openWork("ながい", LONG)
        waitFor("底本")
        click("読む")
        waitFor("古い第1段落")
        waitUntil { application.texts.saved[LONG_ID] == "2020-01-01" }
        compose.waitForIdle()
        waitFor("古い第1段落")
        back()
        click("読む")
        waitFor("第1段落")
        compose.onAllNodes(hasText("古い", substring = true)).assertCountEquals(0)
    }

    @Test
    fun changesTheLookAndKeepsIt() {
        openLong()
        showControls()
        click("表示")
        click("黒")
        // The text is not made for the next mode while all threads are busy.
        val isDone = CountDownLatch(1)
        val threads = maxOf(Runtime.getRuntime().availableProcessors(), 2)
        val busy = CountDownLatch(threads)
        val work = CoroutineScope(Dispatchers.Default)
        repeat(threads) {
            work.launch {
                busy.countDown()
                isDone.await()
            }
        }
        busy.await()
        click("横書き")
        compose.onNodeWithContentDescription("文字を大きくする").performSemanticsAction(SemanticsActions.OnClick)
        compose.waitForIdle()
        val settings = application.settings.reader
        assertEquals(ReaderMode.HorizontalPages, settings.mode)
        assertEquals(21, settings.fontSize)
        assertEquals(PageColor.Black, settings.pageColor)
        val preferences = application.getSharedPreferences("settings", Context.MODE_PRIVATE)
        assertEquals(settings, Settings(preferences).reader)
        isDone.countDown()
        waitUntil { isHorizontal() == true }
    }
}
