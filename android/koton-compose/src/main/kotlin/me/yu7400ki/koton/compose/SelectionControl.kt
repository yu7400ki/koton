package me.yu7400ki.koton.compose

import android.widget.Toast
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.referentialEqualityPolicy
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalViewConfiguration
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextHit
import me.yu7400ki.koton.TextPosition

internal fun Rect.expandedTo(other: Rect) =
    Rect(minOf(left, other.left), minOf(top, other.top), maxOf(right, other.right), maxOf(bottom, other.bottom))

private fun Rect.widenedBy(x: Float, y: Float) = Rect(left - x, top - y, right + x, bottom + y)

/** The diameter of the circle of a handle, and the side of the square around it that takes touches. */
internal val handleDiameter = 24.dp
internal val handleTouchSize = 48.dp

/** The part of a page at each side where a resting finger turns it. */
private val turningSide = 24.dp
private const val FIRST_TURN_MILLIS = 500L
private const val NEXT_TURN_MILLIS = 1_000L

/** The part of the screen at the top and the bottom where a finger scrolls the text, and the largest speed per second. */
private val scrollingEdge = 48.dp
private val scrollingSpeed = 400.dp

/** Makes the [SelectionControl] of the reader of [state]. */
@Composable
internal fun rememberSelectionControl(
    state: DocumentReaderState,
    selection: ReaderSelection,
    names: SelectionNames,
    across: ScrollState? = null,
    obscuredEdges: () -> ObscuredEdges
): SelectionControl {
    val context = LocalContext.current
    val currentEdges by rememberUpdatedState(obscuredEdges)
    val currentNames by rememberUpdatedState(names)
    val density = LocalDensity.current
    val haptics = LocalHapticFeedback.current
    val touchSlop = LocalViewConfiguration.current.touchSlop
    val control =
        remember(state, selection, across, density, haptics, touchSlop, context) {
            SelectionControl(state, selection, across, density, haptics, touchSlop, {
                currentEdges()
            }, { currentNames }) { text ->
                val isCopied = context.copyText(text)
                if (!isCopied) Toast.makeText(context, currentNames.copyFailed, Toast.LENGTH_LONG).show()
                isCopied
            }
        }
    LaunchedEffect(control) { control.moveTextAtEdges() }
    return control
}

/** What a finger, a mouse, a keyboard, and a screen reader do with [selection] in the text of [state]. */
@Stable
internal class SelectionControl(
    private val state: DocumentReaderState,
    val selection: ReaderSelection,
    /** What scrolls a text that is wider than the screen, or null when none is. */
    private val across: ScrollState?,
    private val density: Density,
    private val haptics: HapticFeedback,
    private val touchSlop: Float,
    private val obscuredEdges: () -> ObscuredEdges,
    private val names: () -> SelectionNames,
    /** Puts a text on the clipboard. It returns false after a message to the user when the text is too long. */
    val putOnClipboard: (String) -> Boolean
) {
    /**
     * A drag that selects the text of [layout] from [kept] to the finger or the mouse, which is [selected] now. The place
     * in the text is that of the finger moved by [grip].
     */
    private class Drag(
        val layout: DocumentLayout,
        val kept: PositionRange,
        var selected: PositionRange?,
        val grip: Offset,
        val start: Offset,
        movesStart: Boolean,
        val isOfHandle: Boolean = false,
        val isOfMouse: Boolean = false
    ) {
        var finger by mutableStateOf(start)

        /** Whether the finger moves the start of the range. */
        var movesStart by mutableStateOf(movesStart)

        /** Where the finger was when it turned the page. The range follows it again when it leaves that place. */
        var turnedAt: Offset? = null

        /**
         * Whether the finger was away from the edges that move the text. Until then, only a move toward an edge counts,
         * because the first line and the handles can be there.
         */
        var isFree by mutableStateOf(false)
    }

    private var drag: Drag? by mutableStateOf(null)

    /** The drag that goes on. One ends when another layout is shown, and when the app changes the selection. */
    private val activeDrag: Drag? get() = drag?.takeIf { it.layout === state.layout && selection.range == it.selected }

    private val layout: DocumentLayout? get() = state.layout?.takeUnless { it.isBlank }

    /** The range whose menu the user closed. A range that is selected later is another instance. */
    private var withoutMenu: PositionRange? by mutableStateOf(null, referentialEqualityPolicy())

    /** The range whose start, and not its end, the user moved last. It is compared as an instance as well. */
    private var movedAtStart: PositionRange? by mutableStateOf(null, referentialEqualityPolicy())

    /** Where the keyboard put the end of [range] that it moved. The place in the text can be on two lines. */
    private class MovedEnd(val range: PositionRange?, val spot: LineSpot)

    private var movedEnd: MovedEnd? = null

    val isVertical: Boolean get() = layout?.isVertical == true

    val readerWidth: Float get() = state.area.width.toFloat()

    private val ends: SelectionEnds? by derivedStateOf { selection.range?.let { layout?.endsOf(it) } }

    /** The handles of the selection on all pages, with the places of the layout. */
    val handles: List<SelectionHandle> by derivedStateOf {
        val layout = layout
        val ends = ends
        if (layout == null || ends == null) emptyList() else SelectionHandle.of(ends, layout.isVertical, ::roomAbove)
    }

    /** Whether a part of the text that the reader shows is selected, on any page. */
    val isTextSelected: Boolean get() = layout != null && selection.range != null

    private val selected: SelectedText? by derivedStateOf {
        val layout = layout
        selection.range?.let { range -> layout?.let { SelectedText(range, it.document, this) } }
    }

    /** The text to show the menu for, or null while there is no menu. */
    val openMenu: SelectedText? by derivedStateOf {
        selected?.takeIf {
            it.range !== withoutMenu && activeDrag == null && !state.isMoving && boundsOf(it.range) != null
        }
    }

    /** Returns the area of the characters of [range] that nothing covers at rest, or null when there is none. */
    fun boundsOf(range: PositionRange): Rect? {
        val area = visibleArea ?: return null
        return state.rects(range).filter(area::overlaps).map(area::intersect).reduceOrNull(Rect::expandedTo)
    }

    /**
     * Returns the area on the reader that a menu stays clear of. It has the selected characters and the handles, or only
     * the handle that the user moved last when no menu [fitsBeside] all of them. Returns null when [text] is not the
     * selection or is out of view.
     */
    fun menuAnchor(text: SelectedText, fitsBeside: (Rect) -> Boolean): Rect? {
        val range = selection.range?.takeIf { it == text.range } ?: return null
        val bounds = boundsOf(range) ?: return null
        val shown = shownHandles().filter { visibleArea?.overlaps(touchAreaOf(it)) == true }
        val all = shown.fold(bounds) { area, handle -> area.expandedTo(touchAreaOf(handle)) }
        if (shown.isEmpty() || fitsBeside(all)) return all
        return touchAreaOf(shown.find { it.isStart == (range === movedAtStart) } ?: shown.first())
    }

    /** The part of the reader that nothing covers at rest and that is not scrolled away. */
    private val visibleArea: Rect?
        get() {
            val area = state.clearArea ?: return null
            val across = across ?: return area
            return area.copy(left = across.value.toFloat(), right = (across.value + across.viewportSize).toFloat())
        }

    /** Closes the menu for [text] until the user opens it again. */
    fun closeMenu(text: SelectedText) {
        withoutMenu = text.range
    }

    /** Returns the text of the body or of [note] that is laid out, or null before that. */
    fun wholeOf(note: Int?): PositionRange? = layout?.wholeOf(note)

    fun selectAll(range: PositionRange) {
        withoutMenu = null
        movedAtStart = null
        selection.select(range)
    }

    /** Returns the least distance from the top of the layout to a corner that has a handle above it. */
    private fun roomAbove(): Float = with(density) {
        topCover + (handleDiameter + handleTouchSize).toPx() / 2 - (state.layoutOrigin?.y ?: 0f)
    }

    /** The height at the top in which the status bar or a bar of the app takes the touches. */
    private val topCover: Float
        get() = maxOf(state.area.insetTop.toFloat(), with(density) { obscuredEdges().top.restingHeight.toPx() })

    private val radius = with(density) { handleDiameter.toPx() / 2 }

    /**
     * Returns the middle of the circle of [handle] on the reader. A handle without room at a side of the reader is in it.
     * On a page, which the user cannot scroll, the handle of a character below a bar is beside the bar.
     */
    fun centerOf(handle: SelectionHandle): Offset {
        val place = handle.center(radius) + (state.layoutOrigin ?: Offset.Zero)
        val center = place.copy(x = place.x.coerceIn(radius, maxOf(radius, readerWidth - radius)))
        if (isScrolled) return center
        val top = topCover + radius
        val bottom = with(density) { state.area.height - obscuredEdges().bottom.restingHeight.toPx() } - radius
        return if (top < bottom) center.copy(y = center.y.coerceIn(top, bottom)) else center
    }

    /**
     * Returns the handle that takes a touch at [point] of the reader, or null when the text takes it. A pointer that
     * [isExact], like a mouse, has to be on the handle itself.
     */
    fun handleAt(point: Offset, isExact: Boolean): SelectionHandle? {
        if (state.isMoving) return null
        return shownHandles()
            .filter { point in areaOf(it, if (isExact) handleDiameter else handleTouchSize) }
            .minByOrNull { (point - centerOf(it)).getDistanceSquared() }
    }

    private fun shownHandles(): List<SelectionHandle> {
        val page = state.shownPage
        val top = state.layoutOrigin?.y ?: 0f
        val height = state.area.height.toFloat()
        return handles.filter { it.page == page && it.corner.y + top in 0f..height }
    }

    /** Returns the area on the reader in which touches are for [handle]. */
    private fun touchAreaOf(handle: SelectionHandle): Rect = areaOf(handle, handleTouchSize)

    private fun areaOf(handle: SelectionHandle, size: Dp) = Rect(centerOf(handle), with(density) { size.toPx() / 2 })

    /** Lets a finger at [point] drag [handle]. */
    fun dragHandle(handle: SelectionHandle, point: Offset) {
        val layout = layout ?: return
        val range = selection.range ?: return
        val end = if (handle.isStart) range.end else range.start
        val origin = state.layoutOrigin ?: return
        withoutMenu = null
        movedAtStart = range.takeIf { handle.isStart }
        drag =
            Drag(
                layout,
                kept = PositionRange(end, end),
                selected = range,
                grip = handle.point + origin - point,
                start = point,
                movesStart = handle.isStart,
                isOfHandle = true
            )
    }

    /** Selects the word at [point] and lets the finger there extend it. Returns false when there is no character. */
    fun pressText(point: Offset): Boolean {
        if (state.isMoving) return false
        val layout = layout ?: return false
        val word = layout.document.wordOf(characterAt(point) ?: return false)
        withoutMenu = null
        movedAtStart = null
        selection.selectByUser(word)
        haptics.performHapticFeedback(HapticFeedbackType.LongPress)
        drag = Drag(layout, word, selection.range, Offset.Zero, start = point, movesStart = false)
        return true
    }

    /** Follows the finger of a drag to [point]. */
    fun dragTo(point: Offset) {
        val drag = activeDrag ?: return endDrag()
        drag.finger = point
        if (!drag.isFree) drag.isFree = edgeDepth(point) == 0f
        drag.turnedAt?.let {
            if ((point - it).getDistance() <= touchSlop) return
            drag.turnedAt = null
        }
        follow(drag)
    }

    fun endDrag() {
        drag = null
    }

    /**
     * Takes a tap at [point], which opens or closes the menu on the selected text and ends the selection elsewhere. The
     * space between two lines belongs to them. Returns false when nothing is selected.
     */
    fun takesTap(point: Offset): Boolean {
        val range = selection.range ?: return false
        if (layout == null) return false
        when {
            !isSelectedAt(point) -> selection.clear()
            range === withoutMenu -> withoutMenu = null
            else -> withoutMenu = range
        }
        return true
    }

    private fun isSelectedAt(point: Offset): Boolean {
        val range = selection.range ?: return false
        val metrics = layout?.metrics ?: return false
        val space = (metrics.lineHeight - metrics.fontSize).coerceAtLeast(0f) / 2
        return state.rects(range).any { rect ->
            point in if (isVertical) rect.widenedBy(space, 0f) else rect.widenedBy(0f, space)
        }
    }

    /** Returns whether [point] is in the area of the text, which rests. */
    fun isText(point: Offset): Boolean {
        if (state.isMoving || layout == null || state.hitTest(point) == null) return false
        val scrolled = state.shownText as? ScrolledText ?: return true
        return !scrolled.isEndVisible || point.y < scrolled.endTop
    }

    /** Returns whether there is a character at [point]. */
    fun isCharacter(point: Offset): Boolean = characterAt(point) != null

    private fun characterAt(point: Offset): PositionRange? =
        hitAt(point)?.takeIf { it.isInside && !it.character.isEmpty }?.character

    /** Returns the hit at [point], or null on a repeated line, whose characters are selected where they are first. */
    private fun hitAt(point: Offset): TextHit? =
        state.hitTest(point)?.takeUnless { layout?.lines?.getOrNull(it.line)?.isRepeated == true }

    fun requestFocus() {
        state.requestFocus()
    }

    /** Lets a mouse that went down at [point] select the characters from there on, in place of those selected before. */
    fun dragFrom(point: Offset) {
        val position = hitAt(point)?.position ?: return
        selection.clear()
        dragByMouse(PositionRange(position, position), point, movesStart = false)
    }

    /** Moves the end that the user moved last to a mouse at [point]. Returns false when nothing is selected. */
    fun dragEndTo(point: Offset): Boolean {
        val range = selection.range ?: return false
        val movesStart = range === movedAtStart
        val kept = if (movesStart) range.end else range.start
        dragByMouse(PositionRange(kept, kept), point, movesStart)
        dragTo(point)
        return true
    }

    /**
     * Selects the word at [point] for two [clicks] of a mouse and its paragraph or cell for three, and lets the mouse
     * extend it. Returns false when there is no character.
     */
    fun selectByClicks(point: Offset, clicks: Int): Boolean {
        val document = layout?.document ?: return false
        val character = characterAt(point) ?: return false
        val range =
            if (clicks == 2) document.wordOf(character) else document.partAt(character.start)?.range ?: return false
        withoutMenu = null
        movedAtStart = null
        selection.selectByUser(range)
        dragByMouse(range, point, movesStart = false)
        return true
    }

    /**
     * Opens the menu for the selected text at [point], or for the word there. Returns false when there is no character.
     */
    fun openMenuAt(point: Offset): Boolean {
        val isSelected = isSelectedAt(point)
        val character = characterAt(point)
        if (!isSelected && character == null) return false
        withoutMenu = null
        if (!isSelected && character != null) {
            movedAtStart = null
            layout?.document?.let { selection.selectByUser(it.wordOf(character)) }
        }
        return true
    }

    private fun dragByMouse(kept: PositionRange, point: Offset, movesStart: Boolean) {
        val layout = layout ?: return
        withoutMenu = null
        drag = Drag(layout, kept, selection.range, Offset.Zero, start = point, movesStart, isOfMouse = true)
    }

    /**
     * Moves the end that the user moved last by [step]. Without a selection, it starts before the first character on the
     * screen. Returns false when no text is shown.
     */
    fun moveEnd(step: SelectionStep): Boolean {
        val layout = layout ?: return false
        val range = selection.range
        val movesStart = range != null && range === movedAtStart
        val first = (if (range == null) firstOnScreen(layout) else null)
        val kept = (if (movesStart) range?.end else range?.start) ?: first ?: return false
        val position = (if (movesStart) range?.start else range?.end) ?: kept
        val spot =
            spotOfKeys(range)
                ?: ends?.let { layout.spotOf(it, movesStart) }
                ?: layout.spotAfter(kept)
                ?: return false
        val end = layout.step(step, position, spot, kept, state.columnDistance) ?: return true
        val next = layout.extend(PositionRange(kept, kept), end.position, movesStart) ?: return true
        withoutMenu = null
        selection.selectByUser(next)
        movedAtStart = selection.range.takeIf { if (end.position == kept) movesStart else end.position < kept }
        movedEnd = end.spot?.let { MovedEnd(selection.range, it) }
        return true
    }

    private fun firstOnScreen(layout: DocumentLayout): TextPosition? {
        val lines = (state.shownText as? ScrolledText)?.readableLines() ?: state.shownText?.visibleText()?.lines
        val line = lines?.firstOrNull() ?: return null
        return layout.characterAfter(layout.lines[line].range.start)?.start
    }

    /** Returns where the keyboard put the end of [range], or null when the characters of it tell. */
    private fun spotOfKeys(range: PositionRange?): LineSpot? =
        movedEnd?.takeIf { range != null && it.range === range }?.spot

    /** Brings the end that the keyboard moved on the screen. */
    suspend fun showMovedEnd() {
        val layout = layout ?: return
        val range = selection.range
        val spot = spotOfKeys(range) ?: ends?.let { layout.spotOf(it, isStart = range === movedAtStart) } ?: return
        state.bringIntoView(spot.line)
        val x = spot.along + (state.layoutOrigin ?: return).x
        val space = layout.metrics.fontSize
        across?.run {
            val distance = minOf(x - space - value, 0f) + maxOf(x + space - value - viewportSize, 0f)
            animateScrollBy(distance)
        }
    }

    /** Selects the whole body, or the whole note that the selection or the text on the reader is in. */
    fun selectAll(): Boolean {
        val layout = layout ?: return false
        selectAll(layout.wholeOf((selection.range ?: layout.lines.first().range).start.note))
        return true
    }

    /** Copies the selected text and ends the selection. Returns false when nothing is selected. */
    fun copy(): Boolean {
        val selected = selected ?: return false
        selected.copy()
        return true
    }

    /** Ends the selection. Returns false when nothing is selected. */
    fun clear(): Boolean {
        if (!isTextSelected) return false
        selection.clear()
        return true
    }

    /** Returns whether a character of [part] is selected. */
    fun isSelected(part: SpokenPart): Boolean {
        val range = selection.range ?: return false
        val own = part.range ?: return false
        return layout != null && range.start < own.end && own.start < range.end
    }

    /** Returns what a screen reader can do with the paragraph or the cell of [part] and the selection. */
    fun actionsOf(part: SpokenPart): List<CustomAccessibilityAction> {
        val paragraph = part.range?.let { layout?.document?.partAt(it.start)?.range } ?: return emptyList()
        val names = names()
        val range = selection.range

        fun action(label: String, action: () -> Unit) = CustomAccessibilityAction(label) {
            action()
            true
        }

        fun select(range: PositionRange) {
            withoutMenu = null
            movedAtStart = null
            selection.selectByUser(range)
        }
        if (range == null) return listOf(action(names.select) { select(paragraph) })
        // A selection cannot go from the body to a note.
        val change =
            if (range.start.note != paragraph.start.note) {
                action(names.select) { select(paragraph) }
            } else {
                action(names.extend) { select(range.expandedTo(paragraph)) }
            }
        return listOf(change, action(names.copy) { copy() }, action(names.clear) { clear() })
    }

    private fun follow(drag: Drag) {
        val area = state.clearArea ?: return
        val target = drag.finger + drag.grip
        val hit = hitAt(target.copy(y = target.y.coerceIn(area.top, area.bottom))) ?: return
        select(drag, hit.position)
    }

    private fun select(drag: Drag, position: TextPosition) {
        val range = drag.layout.extend(drag.kept, position, drag.movesStart) ?: return
        // A mouse that has passed no character selects nothing.
        val isEmpty = range.end <= minOf(drag.kept.start, position) || range.start >= maxOf(drag.kept.end, position)
        if (range == selection.range || (selection.range == null && isEmpty)) return
        selection.selectByUser(range)
        drag.selected = selection.range
        drag.movesStart = range.start < drag.kept.start
        if (drag.isOfHandle || drag.isOfMouse) movedAtStart = selection.range.takeIf { drag.movesStart }
        if (drag.isOfHandle) {
            haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
        }
    }

    /** Turns pages and scrolls while the finger of a drag is at an edge, until it is cancelled. */
    suspend fun moveTextAtEdges() {
        snapshotFlow { activeDrag }.collectLatest { drag ->
            if (drag == null) return@collectLatest
            snapshotFlow { directionAtEdge(drag) }.collectLatest { direction ->
                val text = state.shownText
                when {
                    direction == 0 -> Unit
                    text is PagedText -> turnPages(drag, text, direction)
                    text is ScrolledText -> text.scrollWhile({ speedOf(drag) }) { follow(drag) }
                }
            }
        }
    }

    /** Turns to the pages in [direction] as long as the finger of [drag] rests. */
    private suspend fun turnPages(drag: Drag, pages: PagedText, direction: Int) = coroutineScope {
        val forward = (direction < 0) == pages.isVertical
        delay(FIRST_TURN_MILLIS)
        while (pages.hasPage(forward)) {
            launch(start = CoroutineStart.UNDISPATCHED) { state.turn(forward) }
            val page = state.shownPage ?: break
            drag.turnedAt = drag.finger
            // The place of the finger would select most of the page.
            drag.layout.firstPlaceOn(page, forward, drag.kept.start.note)?.let { select(drag, it) }
            delay(NEXT_TURN_MILLIS)
        }
    }

    /** The edge that the finger of [drag] is at: -1 at the left or the top, 1 at the right or the bottom, or 0. */
    private fun directionAtEdge(drag: Drag): Int {
        val depth = edgeDepth(drag.finger)
        val from = edgeDepth(drag.start)
        val isMeant = drag.isFree || depth * from <= 0 || abs(depth) > abs(from) + touchSlop / edgeSize
        return if (isMeant) depth.compareTo(0f) else 0
    }

    private fun speedOf(drag: Drag): Float =
        if (directionAtEdge(drag) == 0) 0f else edgeDepth(drag.finger) * with(density) { scrollingSpeed.toPx() }

    private val isScrolled: Boolean get() = state.shownText is ScrolledText

    private val edgeSize: Float
        get() = with(density) { (if (isScrolled) scrollingEdge else turningSide).toPx() }

    /** Returns how far [point] is in an edge that moves the text, from 0 to 1, or to -1 at the left or the top. */
    private fun edgeDepth(point: Offset): Float {
        val area = state.clearArea ?: return 0f
        val (start, end, place) =
            if (isScrolled) Triple(area.top, area.bottom, point.y) else Triple(area.left, area.right, point.x)
        val size = edgeSize
        val before = (start + size - place) / size
        val after = (place - end + size) / size
        return when {
            before > 0 -> -minOf(before, 1f)
            after > 0 -> minOf(after, 1f)
            else -> 0f
        }
    }

    /** What a magnifier shows of a drag, or null without one. */
    val magnified: Magnified? by derivedStateOf {
        val drag = activeDrag
        val ends = ends
        val origin = state.layoutOrigin
        if (drag == null || drag.isOfMouse || ends == null || origin == null) return@derivedStateOf null
        val end = if (drag.movesStart) ends.first else ends.last
        val line = drag.layout.lines[end.line].rect
        Magnified(
            finger = drag.finger,
            target = drag.finger + drag.grip,
            line = Rect(line.left, line.top, line.right, line.bottom).translate(origin),
            isVertical = drag.layout.isVertical
        )
    }
}

/** The [line] on the reader that a [finger] selects in, at [target]. */
internal data class Magnified(val finger: Offset, val target: Offset, val line: Rect, val isVertical: Boolean)
