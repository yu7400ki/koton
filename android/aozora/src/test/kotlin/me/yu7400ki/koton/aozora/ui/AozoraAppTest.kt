package me.yu7400ki.koton.aozora.ui

import android.content.Context
import android.graphics.Insets
import android.view.ContextThemeWrapper
import android.view.WindowInsets
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertContentDescriptionEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotDisplayed
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDisplayed
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeUp
import java.io.InputStream
import java.util.concurrent.CountDownLatch
import me.yu7400ki.koton.aozora.AozoraApplication
import me.yu7400ki.koton.aozora.MainActivity
import me.yu7400ki.koton.aozora.catalog.ListPerson
import me.yu7400ki.koton.aozora.catalog.ListRow
import me.yu7400ki.koton.aozora.catalog.RYUNOSUKE
import me.yu7400ki.koton.aozora.catalog.SOSEKI
import me.yu7400ki.koton.aozora.catalog.TRANSLATOR
import me.yu7400ki.koton.aozora.catalog.convertedList
import me.yu7400ki.koton.aozora.catalog.listZip
import me.yu7400ki.koton.aozora.library.Settings
import me.yu7400ki.koton.aozora.library.WorkInfo
import me.yu7400ki.koton.aozora.network.Server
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

private val OGAI = ListPerson("000129", "森", "鴎外", "もり", "おうがい", "1862-02-17", "1922-07-08")
private val MANY = ListPerson("many", "多作", "", "たさく", "")
private val DOPPO = ListPerson("000038", "国木田", "独歩", "くにきだ", "どっぽ")

private val ROWS =
    listOf(
        ListRow("1", "こころ", "こころ", SOSEKI, published = "2001-01-01"),
        ListRow("2", "草枕", "くさまくら", SOSEKI, published = "2002-01-01", classification = ""),
        ListRow("3", "武蔵野", "むさしの", DOPPO, published = "2003-01-01", orthography = "旧字旧仮名"),
        ListRow("4", "舞姫", "まいひめ", OGAI, published = "2004-01-01"),
        ListRow("5", "即興詩人", "そっきょうしじん", OGAI, TRANSLATOR, published = "2005-01-01", textUrl = ""),
        ListRow("6", "捕物", "とりもの", RYUNOSUKE, subtitle = "02 二の話", published = "2006-01-01"),
        ListRow("7", "捕物", "とりもの", RYUNOSUKE, subtitle = "01 一の話", published = "2007-01-01")
    ) +
        ('あ'..'ん').map { ListRow("many-$it", "題$it", "$it", MANY, published = "1999-01-01") } +
        // The people after the others let the list of the people scroll to each of them.
        (1..30).map {
            ListRow("last-$it", "末$it", "ん", ListPerson("last-$it", "末", "$it", "ん", ""), published = "1999-01-01")
        } +
        (1..60).map {
            val number = "$it".padStart(3, '0')
            ListRow(
                "old-$it",
                "歌$number",
                "うた$number",
                MANY,
                classification = "NDC 911",
                orthography = "旧字旧仮名",
                published = "1999-01-01"
            )
        }

/** Reads the catalog of the test once [isReadable] is open. */
class TestApplication : AozoraApplication() {
    val isReadable = CountDownLatch(1)

    override fun openCatalog(): InputStream {
        isReadable.await()
        return convertedList(listZip(ROWS)).inputStream()
    }

    override fun server(isOnline: () -> Boolean) = Server("", folder("server"), { false }, "http://127.0.0.1")
}

@OptIn(ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(application = TestApplication::class)
class AozoraAppTest {
    @get:Rule
    val compose = createAndroidComposeRule<MainActivity>()

    private val application get() = compose.activity.application as TestApplication

    @After
    fun readCatalog() = application.isReadable.countDown()

    private fun waitFor(text: String) = compose.waitUntilAtLeastOneExists(hasText(text), 10_000)

    private fun waitWithout(text: String) = compose.waitUntilDoesNotExist(hasText(text), 10_000)

    private fun scrollTo(text: String) {
        compose.waitUntilAtLeastOneExists(hasScrollToNodeAction(), 10_000)
        compose.onNode(hasScrollToNodeAction()).performScrollToNode(hasText(text))
    }

    private fun click(text: String) {
        waitFor(text)
        compose.onNodeWithText(text).performClick()
    }

    private fun type(query: String) {
        compose.waitUntilAtLeastOneExists(hasSetTextAction(), 10_000)
        compose.onNode(hasSetTextAction()).performTextReplacement(query)
    }

    private fun openGenre(name: String) {
        scrollTo(name)
        click(name)
        waitWithout("作家")
    }

    private fun openPerson(name: String) {
        click(SEARCH_HINT)
        type(name)
        val row = hasText(name) and hasText("作品", substring = true)
        compose.waitUntilAtLeastOneExists(row, 10_000)
        compose.onNode(row).performClick()
        compose.waitUntilDoesNotExist(hasSetTextAction(), 10_000)
    }

    @Test
    fun hasReadableBarsBeforeTheAppDraws() {
        for ((qualifier, isLight) in listOf("+night" to false, "+notnight" to true)) {
            RuntimeEnvironment.setQualifiers(qualifier)
            val context = RuntimeEnvironment.getApplication()
            val activity = context.packageManager.getActivityInfo(compose.activity.componentName, 0)
            val theme = ContextThemeWrapper(context, activity.themeResource).theme
            for (name in listOf(android.R.attr.windowLightStatusBar, android.R.attr.windowLightNavigationBar)) {
                val value = theme.obtainStyledAttributes(intArrayOf(name)).getBoolean(0, !isLight)
                assertEquals(qualifier, isLight, value)
            }
        }
    }

    private fun back() {
        compose.runOnUiThread { compose.activity.onBackPressedDispatcher.onBackPressed() }
    }

    @Test
    fun startsAtDiscoverWithTheNewestWorksFirst() {
        readCatalog()
        compose.onNodeWithText("さがす").assertIsSelected()
        compose.waitUntilDoesNotExist(hasContentDescription("読み込み中"), 10_000)
        scrollTo("こころ")
        val places = listOf("舞姫", "草枕", "こころ").map { compose.onNodeWithText(it).getBoundsInRoot().top }
        assertTrue(places[0] < places[1] && places[1] < places[2])
    }

    @Test
    fun leadsFromTheEmptyShelfToTheWorks() {
        click("本棚")
        click("作品をさがす")
        waitFor(SEARCH_HINT)
    }

    @Test
    fun showsTheResultsOfAQueryFromBeforeTheCatalogIsRead() {
        click(SEARCH_HINT)
        type("くさまくら")
        compose.onNodeWithContentDescription("読み込み中").assertIsDisplayed()
        compose.onNodeWithText("草枕").assertDoesNotExist()
        readCatalog()
        waitFor("草枕")
    }

    @Test
    fun updatesTheLibraryWhenTheCatalogIsReadAfterIt() {
        fun wait(condition: () -> Boolean) = compose.waitUntil(10_000) {
            compose.waitForIdle()
            condition()
        }
        wait { application.library != null }
        val library = application.library!!
        val old = WorkInfo("1", "旧題", "", "夏目漱石", "https://card", "https://www.aozora.gr.jp/old.zip", "2019-01-01")
        compose.runOnUiThread { library.open(old) }
        readCatalog()
        wait { library.records["1"]?.work?.title == "こころ" }
    }

    @Test
    fun namesTheEmptySearchFieldForScreenReaders() {
        click(SEARCH_HINT)
        compose.waitUntilAtLeastOneExists(hasSetTextAction(), 10_000)
        compose.onNode(hasSetTextAction()).assertContentDescriptionEquals(SEARCH_HINT)
    }

    @Test
    fun startsTheResultsOfAnotherQueryAtTheTop() {
        readCatalog()
        click(SEARCH_HINT)
        type("題")
        waitFor("題あ")
        scrollTo("題も")
        type("題 多作")
        waitFor("題あ")
        compose.onNodeWithText("題あ").assertIsDisplayed()
    }

    @Test
    fun leavesTheHeightOfTheKeyboardFreeBelowTheResults() {
        readCatalog()
        click(SEARCH_HINT)
        type("題")
        waitFor("題あ")
        val keyboard = 300
        compose.runOnUiThread {
            val insets = Insets.of(0, 0, 0, keyboard)
            compose.activity.window.decorView
                .dispatchApplyWindowInsets(WindowInsets.Builder().setInsets(WindowInsets.Type.ime(), insets).build())
        }
        compose.onNode(hasScrollToNodeAction()).performTouchInput { repeat(20) { swipeUp(durationMillis = 50) } }
        val end = compose.onNodeWithText("題ん").fetchSemanticsNode().boundsInRoot.bottom
        assertTrue(end <= compose.onRoot().fetchSemanticsNode().size.height - keyboard)
    }

    @Test
    fun keepsTheQueriesWhoseResultsWereOpened() {
        readCatalog()
        openPerson("夏目漱石")
        back()
        compose.waitUntilAtLeastOneExists(hasSetTextAction(), 10_000)
        compose.onNodeWithContentDescription("検索語を消去").performClick()
        waitFor("検索履歴")
        click("夏目漱石")
        waitFor("なつめ そうせき\u30001867–1916\u30002 作品")
    }

    @Test
    fun showsTheHiddenWorksOfAPersonWithoutModernWorks() {
        application.settings.modernOnly = true
        readCatalog()
        openPerson("国木田独歩")
        waitFor("その他の文字遣いの 1 作品を表示")
        compose.onNodeWithText("武蔵野").assertDoesNotExist()
        click("その他の文字遣いの 1 作品を表示")
        waitFor("武蔵野")
        assertTrue(application.settings.modernOnly)
    }

    @Test
    fun keepsTheChoiceOfTheOrthography() {
        readCatalog()
        openPerson("国木田独歩")
        waitFor("武蔵野")
        click("新字新仮名")
        waitWithout("武蔵野")
        val preferences = application.getSharedPreferences("settings", Context.MODE_PRIVATE)
        assertTrue(Settings(preferences).modernOnly)
    }

    @Test
    fun showsTheWorksWithoutAGenreAfterTheOthers() {
        readCatalog()
        openPerson("夏目漱石")
        waitFor("草枕")
        click("分類")
        click("小説・物語")
        waitWithout("草枕")
        click("分類のない 1 作品を表示")
        waitFor("草枕")
        compose.onNodeWithText("こころ").assertIsDisplayed()
    }

    @Test
    fun separatesTheTranslationsOfAPersonFromTheOtherWorks() {
        readCatalog()
        openPerson("森鴎外")
        waitFor("舞姫")
        compose.onNodeWithText("即興詩人").assertDoesNotExist()
        click("翻訳者")
        waitFor("即興詩人")
        waitWithout("舞姫")
    }

    @Test
    fun opensASeriesInTheOrderOfItsNumbers() {
        readCatalog()
        openPerson("芥川竜之介")
        click("捕物")
        waitFor("01 一の話")
        val places = listOf("01 一の話", "02 二の話").map { compose.onNodeWithText(it).getBoundsInRoot().top }
        assertTrue(places[0] < places[1])
    }

    @Test
    fun movesAListToTheKanaOfTheIndex() {
        readCatalog()
        openGenre("小説・物語")
        waitFor("題あ")
        compose.onNodeWithContentDescription("や行へ移動").performSemanticsAction(SemanticsActions.OnClick)
        waitFor("題や")
        compose.waitUntil(10_000) { compose.onNodeWithText("題や").isDisplayed() }
    }

    @Test
    fun hasNoIndexOfAListThatTheFiltersLeaveShort() {
        application.settings.modernOnly = true
        readCatalog()
        openGenre("詩歌")
        waitFor("その他の文字遣いの 60 作品を表示")
        compose.onNodeWithContentDescription("あ行へ移動").assertDoesNotExist()
        click("新字新仮名")
        compose.waitUntilAtLeastOneExists(hasContentDescription("あ行へ移動"), 10_000)
    }

    @Test
    fun startsThePeopleAtTheChosenKana() {
        readCatalog()
        compose.onNodeWithContentDescription("ま行の作家").performClick()
        waitFor("森鴎外")
        compose.onNodeWithText("森鴎外").assertIsDisplayed()
        compose.onNodeWithText("芥川竜之介").assertIsNotDisplayed()
    }

    @Test
    fun leadsToTheCardOfAWorkWithoutAText() {
        readCatalog()
        openPerson("森鴎外")
        click("翻訳者")
        click("即興詩人")
        click("図書カードを開く")
        val intent = shadowOf(application).nextStartedActivity
        assertEquals("https://www.aozora.gr.jp/cards/000129/card5.html", intent.dataString)
    }

    @Test
    fun returnsToTheSameScreenAfterTheActivityEnds() {
        readCatalog()
        openPerson("夏目漱石")
        click("こころ")
        waitFor("底本")
        compose.onNodeWithText("図書カードを開く").assertDoesNotExist()
        compose.activityRule.scenario.recreate()
        waitFor("底本")
        back()
        waitFor("草枕")
        back()
        waitFor("夏目漱石")
        compose.onNode(hasSetTextAction() and hasText("夏目漱石")).assertIsDisplayed()
    }
}
