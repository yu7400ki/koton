package me.yu7400ki.koton.compose

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ActivityInfo
import android.graphics.Rect as AndroidRect
import android.os.TransactionTooLargeException
import android.view.ActionMode
import android.view.MenuItem
import android.view.Window
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.TouchInjectionScope
import androidx.compose.ui.test.click
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.Implementation
import org.robolectric.annotation.Implements
import org.robolectric.shadows.ShadowClipboardManager
import org.robolectric.shadows.ShadowToast

private const val SENTENCE = "私は図書館で本を読む。"

/** A clipboard that refuses texts of more than [LIMIT] characters. */
@Implements(ClipboardManager::class)
class SmallClipboard : ShadowClipboardManager() {
    @Implementation
    override fun setPrimaryClip(clip: ClipData) {
        if (clip.getItemAt(0).text.length > LIMIT) throw RuntimeException(TransactionTooLargeException())
        super.setPrimaryClip(clip)
    }

    companion object {
        const val LIMIT = 1_000
    }
}

/** Tests the menu for selected text, the clipboard, and the back gesture. */
@Config(shadows = [NoMagnifier::class, SmallClipboard::class])
class SelectionMenuTest : ReaderTest() {
    private val selection = ReaderSelection()
    private var labels by mutableStateOf(ReaderSelectionLabels.Default)
    private var menu: @Composable (SelectedText) -> Unit by mutableStateOf({ ReaderDefaults.SelectionMenu(it) })
    private var spaceAbove by mutableStateOf(0.dp)
    private lateinit var activity: Activity

    /** A menu of the device with what it asks of the app. */
    private class ShownMenu(val mode: ActionMode, val callback: ActionMode.Callback2) {
        val items: List<MenuItem> get() = with(mode.menu) { List(size()) { getItem(it) } }
        val firstItems = items
        val names get() = items.map { it.title.toString() }
    }

    private var shownMenu: ShownMenu? = null

    init {
        document = Document.fromPlainText(List(60) { SENTENCE.repeat(6) }.joinToString("\n"))
    }

    @Composable
    override fun Text(state: DocumentReaderState) {
        val context = LocalContext.current as Activity
        if (!::activity.isInitialized) {
            activity = context
            recordMenus()
        }
        Column {
            Spacer(Modifier.height(spaceAbove))
            DocumentReader(
                document = document,
                font = font,
                modifier = Modifier.requiredSize(size).testTag("reader"),
                state = state,
                selection = selection,
                style = style,
                contentInsets = contentInsets,
                labels = ReaderLabels(selection = labels),
                selectionMenu = { menu(it) }
            )
        }
    }

    private fun recordMenus() {
        val window = activity.window
        val original = window.callback
        window.callback =
            object : Window.Callback by original {
                private var callback: ActionMode.Callback? = null

                override fun onWindowStartingActionMode(callback: ActionMode.Callback, type: Int): ActionMode? {
                    assertEquals(ActionMode.TYPE_FLOATING, type)
                    this.callback = callback
                    return null
                }

                override fun onActionModeStarted(mode: ActionMode) {
                    shownMenu = ShownMenu(mode, callback as ActionMode.Callback2)
                }

                override fun onActionModeFinished(mode: ActionMode) {
                    if (shownMenu?.mode === mode) shownMenu = null
                }
            }
    }

    private val modes = listOf(ReaderMode.VerticalPages, ReaderMode.HorizontalPages, ReaderMode.HorizontalScroll)

    private fun range(start: Int, end: Int, block: Int = 0) =
        PositionRange(TextPosition(block, start), TextPosition(block, end))

    private fun choose(name: String) {
        val menu = checkNotNull(shownMenu)
        change { assertTrue(menu.callback.onActionItemClicked(menu.mode, menu.items.single { it.title == name })) }
    }

    private val contentRect: Rect
        get() = with(checkNotNull(shownMenu)) {
            val rect = AndroidRect()
            composeRule.runOnIdle { callback.onGetContentRect(mode, activity.window.decorView, rect) }
            Rect(rect.left.toFloat(), rect.top.toFloat(), rect.right.toFloat(), rect.bottom.toFloat())
        }

    private val clipboard get() = activity.getSystemService(ClipboardManager::class.java)

    private fun touch(block: TouchInjectionScope.() -> Unit) {
        reader.performTouchInput(block)
        composeRule.waitForIdle()
    }

    private fun DocumentReaderState.centerOf(offset: Int, block: Int = 0) =
        rects(character(block, offset)).single().center

    private fun goBack() {
        composeRule.runOnUiThread { (activity as ComponentActivity).onBackPressedDispatcher.onBackPressed() }
        composeRule.waitForIdle()
    }

    /** Returns the area in which a touch moves the handle at the start or the end of the selection. */
    private fun DocumentReaderState.handleArea(isStart: Boolean): Rect {
        val rects = rects(checkNotNull(selection.range))
        val isVertical = style.mode == ReaderMode.VerticalPages
        val rect = if (isStart) rects.first() else rects.last()
        val center =
            when {
                isVertical && isStart -> rect.topRight + Offset(12f, if (rect.top >= 36) -12f else 12f)
                isVertical || isStart -> rect.bottomLeft + Offset(-12f, 12f)
                else -> rect.bottomRight + Offset(12f, 12f)
            }
        return Rect(center, 24f)
    }

    private fun installReceiver(context: Context, permission: String? = null, isExported: Boolean = true) {
        val name = ComponentName("dictionary$permission$isExported", "Search")
        val packages = shadowOf(context.packageManager)
        val info =
            ActivityInfo().apply {
                packageName = name.packageName
                this.name = name.className
                nonLocalizedLabel = "Dictionary $permission $isExported"
                exported = isExported
                this.permission = permission
            }
        packages.addOrUpdateActivity(info)
        packages.addIntentFilterForActivity(
            name,
            IntentFilter(Intent.ACTION_PROCESS_TEXT).apply {
                addCategory(Intent.CATEGORY_DEFAULT)
                addDataType("text/plain")
            }
        )
    }

    @Test
    fun theMenuHasTheActionsInOrder() {
        val chosen = mutableListOf<PositionRange>()
        var label by mutableStateOf("Mark")
        menu = {
            ReaderDefaults.SelectionMenu(
                it,
                listOf(
                    SelectionMenuItem(label) { text ->
                        assertNull("The menu is closed", shownMenu)
                        chosen += text.range
                    },
                    SelectionMenuItem("Look up") {}
                )
            )
        }
        showReady()
        installReceiver(activity)
        installReceiver(activity, permission = "secret")
        installReceiver(activity, isExported = false)
        assertNull(shownMenu)
        change { selection.select(range(2, 5)) }
        assertEquals(listOf("Copy", "Mark", "Look up", "Select all", "Dictionary null true"), shownMenu?.names)
        val shown = shownMenu
        change { label = "Highlight" }
        assertEquals("Highlight", shownMenu?.names?.get(1))
        assertEquals("The menu stays open", shown?.mode, shownMenu?.mode)
        choose("Highlight")
        assertEquals(listOf(range(2, 5)), chosen)
        assertEquals(range(2, 5), selection.range)
        assertNull(shownMenu)
    }

    @Test
    fun theItemsStayAndTheFirstOnesWorkAfterOthersReplaceThem() {
        val chosen = mutableListOf<String>()
        val names = listOf("Mark", "Look up")
        menu = {
            ReaderDefaults.SelectionMenu(it, names.map { name -> SelectionMenuItem(name) { chosen += name } })
        }
        showReady()
        for ((index, name) in (names + "Select all").withIndex()) {
            change { selection.select(range(2, 5 + index)) }
            val shown = checkNotNull(shownMenu)
            val item = shown.firstItems.single { it.title == name }
            assertTrue("The items did not change", shown.items.any { it === item })
            change { shown.mode.invalidate() }
            assertTrue(shown.items.none { it === item })
            change { assertTrue(shown.callback.onActionItemClicked(shown.mode, item)) }
            if (name in names) assertNull(shownMenu)
        }
        assertEquals(names, chosen)
        assertEquals(TextPosition.Start, selection.range?.start)
    }

    @Test
    fun aMenuThatTheSystemEndsOpensWithATap() {
        val state = showReady()
        change { selection.select(range(2, 5)) }
        change { checkNotNull(shownMenu).mode.finish() }
        assertNull(shownMenu)
        assertEquals(range(2, 5), selection.range)
        touch { click(state.centerOf(3)) }
        assertNotNull(shownMenu)
    }

    @Test
    fun otherAppsReceiveTheText() {
        showReady()
        installReceiver(activity)
        change { selection.select(range(2, 5)) }
        choose("Dictionary null true")
        val intent = shadowOf(activity).nextStartedActivity
        assertEquals(Intent.ACTION_PROCESS_TEXT, intent.action)
        assertEquals("text/plain", intent.type)
        assertEquals("Search", intent.component?.className)
        @Suppress("DEPRECATION")
        assertEquals("図書館" as Any, intent.extras?.get(Intent.EXTRA_PROCESS_TEXT))
        assertTrue(intent.getBooleanExtra(Intent.EXTRA_PROCESS_TEXT_READONLY, false))
        assertEquals(range(2, 5), selection.range)

        change { document = Document.fromPlainText("あ".repeat(100_001)) }
        change { selection.select(range(0, 100_000)) }
        assertEquals(3, shownMenu?.items?.size)
        change { selection.select(range(0, 100_001)) }
        assertEquals("All is selected and too long", listOf("Copy"), shownMenu?.names)
    }

    @Test
    fun aCopyEndsTheSelection() {
        showReady()
        change { selection.select(PositionRange(TextPosition(0, 62), TextPosition(1, 5))) }
        choose("Copy")
        assertNull(selection.range)
        assertNull(shownMenu)
        val clip = checkNotNull(clipboard.primaryClip)
        assertEquals(listOf("text/plain"), List(clip.description.mimeTypeCount) { clip.description.getMimeType(it) })
        assertEquals(SENTENCE.repeat(6).drop(62) + "\n私は図書館", clip.getItemAt(0).text)
        assertNull(ShadowToast.getLatestToast())
    }

    @Test
    fun aTextThatIsTooLongStaysSelected() {
        showReady()
        change { selection.select(range(0, 3)) }
        choose("Select all")
        choose("Copy")
        assertEquals(PositionRange(TextPosition.Start, document.end), selection.range)
        assertEquals("The text is too long to be copied", ShadowToast.getTextOfLatestToast())
        assertNull(clipboard.primaryClip)
        change { labels = ReaderSelectionLabels(copyFailed = "No") }
        touch { click(Offset(200f, 200f)) }
        choose("Copy")
        assertEquals("No", ShadowToast.getTextOfLatestToast())
    }

    @Test
    fun allOfTheBodyOrOfANoteIsSelected() {
        document =
            buildDocument {
                val note = note { paragraph("注の本文") }
                paragraph {
                    text("本文")
                    noteMark("1", note)
                }
                paragraph("終わり")
            }
        showReady()
        change { selection.select(range(1, 2)) }
        choose("Select all")
        assertEquals(PositionRange(TextPosition(0, 0), TextPosition(1, 3)), selection.range)
        assertEquals("The menu opens again", listOf("Copy"), shownMenu?.names)
        change { selection.select(PositionRange(TextPosition(0, 1, 0), TextPosition(0, 2, 0))) }
        choose("Select all")
        assertEquals(PositionRange(TextPosition(0, 0, 0), TextPosition(0, 4, 0)), selection.range)
    }

    @Test
    fun aTapOnTheSelectedTextOpensAndClosesTheMenu() {
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            change { selection.select(range(2, 12)) }
            assertNotNull("$mode", shownMenu)
            repeat(2) {
                touch { click(state.centerOf(7)) }
                assertNull("$mode", shownMenu)
                touch { click(state.centerOf(7)) }
                assertNotNull("$mode", shownMenu)
            }
            val besideLine = if (mode == ReaderMode.VerticalPages) Offset(-16f, 0f) else Offset(0f, 16f)
            touch { click(state.centerOf(7) + besideLine) }
            assertNull("The space between the lines belongs to the text in $mode", shownMenu)
            assertNotNull(selection.range)
            change { selection.select(range(2, 11)) }
            assertNotNull("The menu of another selection opens in $mode", shownMenu)
            assertEquals(range(2, 11), selection.range)
            change { selection.clear() }
            assertNull(shownMenu)
        }
    }

    @Test
    fun theMenuWaitsUntilTheSelectionRests() {
        val state = showReady()
        for (mode in modes) {
            change {
                style = style.copy(mode = mode)
                state.requestScrollTo(TextPosition.Start)
            }
            touch {
                down(state.centerOf(3))
                advanceEventTime(viewConfiguration.longPressTimeoutMillis + 100)
                move()
            }
            assertEquals(range(2, 5), selection.range)
            assertNull("$mode", shownMenu)
            touch { up() }
            assertNotNull("$mode", shownMenu)
            touch { click(state.centerOf(3)) }
            assertNull("$mode", shownMenu)
            touch { down(state.handleArea(isStart = false).center) }
            touch { up() }
            assertNotNull("The handle opens the menu in $mode", shownMenu)

            if (mode == ReaderMode.HorizontalScroll) {
                touch {
                    down(Offset(200f, 600f))
                    moveBy(Offset(0f, -60f))
                }
                assertNull(shownMenu)
                touch {
                    advanceEventTime(1_000)
                    up()
                }
                assertNotNull(shownMenu)
            }
            change { state.requestScrollTo(TextPosition(40, 0)) }
            assertNull("The text is not on the screen in $mode", shownMenu)
            change { state.requestScrollTo(TextPosition.Start) }
            assertNotNull("$mode", shownMenu)
            change { selection.clear() }
        }
    }

    @Test
    fun theMenuStaysClearOfTheTextAndTheHandles() {
        spaceAbove = 70.dp
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            change { selection.select(range(40, 55)) }
            val bounds = state.rects(range(40, 55)).reduce { a, b ->
                Rect(minOf(a.left, b.left), minOf(a.top, b.top), maxOf(a.right, b.right), maxOf(a.bottom, b.bottom))
            }
            val all = listOf(state.handleArea(isStart = true), state.handleArea(isStart = false), bounds)
            val expected =
                Rect(all.minOf { it.left }, all.minOf { it.top }, all.maxOf { it.right }, all.maxOf { it.bottom })
            assertNear("$mode", expected.translate(0f, 70f), contentRect)
        }
    }

    @Test
    fun theMenuStaysInItsPlaceWhileItCloses() {
        showReady()
        change { selection.select(range(40, 55)) }
        val menu = checkNotNull(shownMenu)
        val before = AndroidRect()
        val after = AndroidRect()
        menu.callback.onGetContentRect(menu.mode, activity.window.decorView, before)
        change { selection.clear() }
        menu.callback.onGetContentRect(menu.mode, activity.window.decorView, after)
        assertEquals(before, after)
    }

    @Test
    fun withoutRoomTheMenuStaysClearOfTheHandleThatMovedLast() {
        size = DpSize(412.dp, 892.dp)
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            val lines = checkNotNull(state.layout).linesOf(0)
            val last = state.layout!!.lines[if (mode == ReaderMode.HorizontalScroll) lines.first + 23 else lines.last]
            val whole = PositionRange(TextPosition.Start, last.range.end)
            change { selection.select(whole) }
            assertNear("$mode", state.handleArea(isStart = false), contentRect)
            val step = state.centerOf(1) - state.centerOf(0)
            touch {
                down(state.handleArea(isStart = true).center)
                moveBy(step)
                up()
            }
            assertEquals(TextPosition(0, 1), selection.range?.start)
            assertNear("$mode", state.handleArea(isStart = true), contentRect)
            touch {
                down(state.handleArea(isStart = false).center)
                up()
            }
            assertNear("$mode", state.handleArea(isStart = false), contentRect)
            change { selection.clear() }
        }
    }

    @Test
    fun aMenuOfTheAppTakesThePlaceOfThatOfTheDevice() {
        lateinit var selected: SelectedText
        var presses = 0
        var place by mutableStateOf(IntOffset.Zero)
        menu = {
            selected = it
            Box(
                Modifier.offset { place }.size(40.dp).testTag("menu").clickable {
                    presses += 1
                    it.copy()
                }
            )
        }
        val state = showReady()
        for (mode in modes) {
            change { style = style.copy(mode = mode) }
            change { selection.select(range(2, 5)) }
            assertNull(shownMenu)
            assertEquals("図書館", selected.text)
            assertEquals(state.rects(range(2, 5)).single(), selected.bounds)
            // The menu is above the handle.
            val handle = state.handleArea(isStart = false).center
            change { place = IntOffset(handle.x.toInt() - 20, handle.y.toInt() - 20) }
            touch { click(handle) }
            assertNull("$mode", selection.range)
            assertEquals("図書館", clipboard.primaryClip?.getItemAt(0)?.text)
        }
        assertEquals(3, presses)
    }

    @Test
    fun goingBackOnlyEndsTheSelection() {
        var leaves = 0
        val state = newState()
        composeRule.setContent {
            Reader(state)
            BackHandler { leaves += 1 }
        }
        composeRule.waitForIdle()
        val position = state.position
        val menus = listOf<@Composable (SelectedText) -> Unit>({ ReaderDefaults.SelectionMenu(it) }, {})
        for ((index, content) in menus.withIndex()) {
            change { menu = content }
            for (isOpen in listOf(true, false)) {
                change { selection.select(range(2, 5)) }
                if (!isOpen) touch { click(state.centerOf(3)) }
                assertEquals(index == 0 && isOpen, shownMenu != null)
                goBack()
                assertNull(selection.range)
                assertNull(shownMenu)
            }
        }
        assertEquals(0, leaves)
        assertEquals(position, state.position)
        goBack()
        assertEquals(1, leaves)
        // The user does not see a selection of a substitute.
        change { selection.select(range(2, 5)) }
        change { isSubstituted = true }
        goBack()
        assertEquals(2, leaves)
        assertNotNull(selection.range)
        assertFalse(activity.isFinishing)
    }

    private fun assertNear(message: String, expected: Rect, actual: Rect) {
        val differences =
            listOf(
                expected.left - actual.left,
                expected.top - actual.top,
                expected.right - actual.right,
                expected.bottom - actual.bottom
            )
        assertTrue("$message: expected $expected but was $actual", differences.all { it in -1f..1f })
    }
}
