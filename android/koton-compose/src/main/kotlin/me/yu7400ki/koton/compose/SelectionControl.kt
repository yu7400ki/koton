package me.yu7400ki.koton.compose

import android.widget.Toast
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
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.PositionRange
import me.yu7400ki.koton.TextPosition

private fun Rect.expandedTo(other: Rect) =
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
    obscuredEdges: () -> ObscuredEdges
): SelectionControl {
    val context = LocalContext.current
    val currentEdges by rememberUpdatedState(obscuredEdges)
    val currentNames by rememberUpdatedState(names)
    val density = LocalDensity.current
    val haptics = LocalHapticFeedback.current
    val touchSlop = LocalViewConfiguration.current.touchSlop
    val control =
        remember(state, selection, density, haptics, touchSlop, context) {
            SelectionControl(state, selection, density, haptics, touchSlop, { currentEdges() }) { text ->
                val isCopied = context.copyText(text)
                if (!isCopied) Toast.makeText(context, currentNames.copyFailed, Toast.LENGTH_LONG).show()
                isCopied
            }
        }
    LaunchedEffect(control) { control.moveTextAtEdges() }
    return control
}

/** What a finger does with [selection] in the text of [state]. */
@Stable
internal class SelectionControl(
    private val state: DocumentReaderState,
    val selection: ReaderSelection,
    private val density: Density,
    private val haptics: HapticFeedback,
    private val touchSlop: Float,
    private val obscuredEdges: () -> ObscuredEdges,
    /** Puts a text on the clipboard. It returns false after a message to the user when the text is too long. */
    val putOnClipboard: (String) -> Boolean
) {
    /**
     * A drag that selects the text of [layout] from [kept] to the finger, which is [selected] now. The place in the text
     * is that of the finger moved by [grip].
     */
    private class Drag(
        val layout: DocumentLayout,
        val kept: PositionRange,
        var selected: PositionRange?,
        val isOfHandle: Boolean,
        val grip: Offset,
        val start: Offset,
        movesStart: Boolean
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

    /** The range whose start handle, and not its end handle, moved last. It is compared as an instance as well. */
    private var movedAtStart: PositionRange? by mutableStateOf(null, referentialEqualityPolicy())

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
        val area = state.clearArea ?: return null
        return state.rects(range).filter(area::overlaps).map(area::intersect).reduceOrNull(Rect::expandedTo)
    }

    /**
     * Returns the area on the reader that a menu stays clear of. It has the selected characters and the handles, or only
     * the handle that the user moved last when no menu [fitsBeside] all of them.
     */
    fun menuAnchor(fitsBeside: (Rect) -> Boolean): Rect {
        val range = selection.range ?: return Rect.Zero
        val bounds = boundsOf(range) ?: return Rect.Zero
        val shown = shownHandles()
        val all = shown.fold(bounds) { area, handle -> area.expandedTo(touchAreaOf(handle)) }
        if (shown.isEmpty() || fitsBeside(all)) return all
        return touchAreaOf(shown.find { it.isStart == (range === movedAtStart) } ?: shown.first())
    }

    /** Closes the menu for [text] until the user opens it again. */
    fun closeMenu(text: SelectedText) {
        withoutMenu = text.range
    }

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

    /** Returns the handle that takes a touch at [point] of the reader, or null when the text takes it. */
    fun handleAt(point: Offset): SelectionHandle? {
        if (state.isMoving) return null
        return shownHandles()
            .filter { point in touchAreaOf(it) }
            .minByOrNull { (point - centerOf(it)).getDistanceSquared() }
    }

    private fun shownHandles(): List<SelectionHandle> {
        val page = state.shownPage
        val top = state.layoutOrigin?.y ?: 0f
        val height = state.area.height.toFloat()
        return handles.filter { it.page == page && it.corner.y + top in 0f..height }
    }

    /** Returns the area on the reader in which touches are for [handle]. */
    private fun touchAreaOf(handle: SelectionHandle): Rect =
        Rect(centerOf(handle), with(density) { handleTouchSize.toPx() / 2 })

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
                isOfHandle = true,
                grip = handle.point + origin - point,
                start = point,
                movesStart = handle.isStart
            )
    }

    /** Selects the word at [point] and lets the finger there extend it. Returns false when there is no character. */
    fun pressText(point: Offset): Boolean {
        if (state.isMoving) return false
        val layout = layout ?: return false
        val hit = state.hitTest(point)?.takeIf { it.isInside && !it.character.isEmpty } ?: return false
        val word = layout.document.wordOf(hit.character)
        withoutMenu = null
        movedAtStart = null
        selection.selectByUser(word)
        haptics.performHapticFeedback(HapticFeedbackType.LongPress)
        drag = Drag(layout, word, selection.range, isOfHandle = false, Offset.Zero, start = point, movesStart = false)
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
        val metrics = layout?.metrics ?: return false
        val space = (metrics.lineHeight - metrics.fontSize).coerceAtLeast(0f) / 2
        val isOnText = state.rects(range).any { rect ->
            point in if (isVertical) rect.widenedBy(space, 0f) else rect.widenedBy(0f, space)
        }
        when {
            !isOnText -> selection.clear()
            range === withoutMenu -> withoutMenu = null
            else -> withoutMenu = range
        }
        return true
    }

    private fun follow(drag: Drag) {
        val area = state.clearArea ?: return
        val target = drag.finger + drag.grip
        val hit = state.hitTest(target.copy(y = target.y.coerceIn(area.top, area.bottom))) ?: return
        select(drag, hit.position)
    }

    private fun select(drag: Drag, position: TextPosition) {
        val range = drag.layout.extend(drag.kept, position, drag.movesStart) ?: return
        if (range == selection.range) return
        selection.selectByUser(range)
        drag.selected = selection.range
        drag.movesStart = range.start < drag.kept.start
        if (drag.isOfHandle) {
            if (drag.movesStart) movedAtStart = selection.range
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
            select(drag, drag.layout.firstPlaceOn(page, forward, drag.kept.start.note))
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
        if (drag == null || ends == null || origin == null) return@derivedStateOf null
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
