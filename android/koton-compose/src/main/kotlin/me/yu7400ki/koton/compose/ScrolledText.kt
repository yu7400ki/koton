package me.yu7400ki.koton.compose

import android.icu.lang.UCharacter
import android.icu.lang.UProperty
import androidx.compose.animation.core.animate
import androidx.compose.foundation.MutatePriority
import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.runtime.structuralEqualityPolicy
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.unit.dp
import java.util.IdentityHashMap
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlin.math.roundToLong
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.LayoutLine
import me.yu7400ki.koton.PlacedImage
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.TextRun
import me.yu7400ki.koton.pager.MoveCause

/** The space below a text that nothing follows. */
private val spaceBelowText = 32.dp

/** What covers the top of the screen: [inset] pixels of the screen itself, and a bar of [height] that comes and goes. */
private data class TopCover(val inset: Int, val height: Int, val isShown: Boolean) {
    /** The height that is covered at rest. */
    val resting: Int get() = if (isShown) maxOf(inset, height) else inset

    /** The height that is covered while the bar is shown. The content after the text goes up to it. */
    val full: Int get() = maxOf(inset, height)
}

/**
 * The cover below which a jump puts its line. It is the current one until the bar comes or goes, and the last one that
 * the text was shown with from then on.
 */
private class JumpCover {
    /** The cover that the text was shown with. It is no state, because it does not change what [resolve] returns. */
    private var shown: TopCover? = null
    private var follows = true

    /** Returns whether the line of the jump goes with [current], because the bar neither came nor went. */
    private fun isFollowing(current: TopCover): Boolean =
        shown?.let { follows && it.isShown == current.isShown } ?: true

    fun resolve(current: TopCover): TopCover = shown?.takeUnless { isFollowing(current) } ?: current

    /** Shows the text with the cover [current]. */
    fun show(current: TopCover) {
        val resolved = resolve(current)
        follows = resolved == current && follows
        shown = resolved
    }

    /** Returns this cover on a screen of another size, which covers [inset] pixels itself. */
    fun onOtherScreen(inset: Int) = JumpCover().also {
        it.shown = shown?.copy(inset = inset)
        it.follows = follows
    }
}

/**
 * The content after the text while it is on the screen. It goes up to the end of [cover], which was decided when
 * [fullCover] was the height of what can cover the top. The highest place that it reached then is [top].
 */
private data class ShownEnd(val cover: Int, val fullCover: Int, val top: Int) {
    /**
     * Returns the cover up to which the content goes when [fullCover] can cover the top. The content stays in its place.
     */
    fun coverFor(fullCover: Int): Int = when {
        fullCover == this.fullCover || top <= cover -> cover
        else -> minOf(fullCover, top)
    }
}

/** Horizontal text that scrolls, with the content after it, starting at a place. */
@Stable
internal class ScrolledText(initialLayout: DocumentLayout, initialPlace: Place, initialScreen: TextScreen) :
    MovableText {
    /** A place where the text came to rest. [isForward] is whether it is further down than the rest before it. */
    private class Rest(
        val place: Place,
        val cause: MoveCause,
        val isForward: Boolean,
        val percent: Int,
        val isTextEndShown: Boolean
    )

    /** A motion to a [target] that was decided at its start. [velocity] is in pixels per second. */
    private class Motion(val target: Double) {
        var velocity = 0f
    }

    private var text by mutableStateOf(LaidOutLines(initialLayout))
    private var screen by mutableStateOf(initialScreen)
    private var place by mutableStateOf(initialPlace.run { copy(endFillsScreen = isAtEnd && endFillsScreen) })

    /**
     * What a scroll left in its place on the screen. It is null while the text is where a jump to [place] put it, which
     * is below [jumpCover].
     */
    private var scrolledAnchor: StripAnchor? by mutableStateOf(null)
    private var jumpCover by mutableStateOf(JumpCover())

    /** The content after the text as it was placed last, or null while it is not on the screen. */
    private var shownEnd: ShownEnd? by mutableStateOf(null)

    private var obscuredEdges: () -> ObscuredEdges by mutableStateOf({ ObscuredEdges.None })

    /** Whether there is content after the text. */
    private var hasEnd by mutableStateOf(false)

    /** The height of the content after the text, which is known once it was on the screen. */
    var endHeight: Int by mutableIntStateOf(0)

    /** The scope of the motions, and what takes the focus. They are null while the text is not on the screen. */
    private var scope: CoroutineScope? = null
    private var focusRequester: FocusRequester? = null

    private var rest: Rest? by mutableStateOf(null)
    private var takenRest: Rest? = null
    private var topOfRest = 0.0

    /** What would have been a stop while the text was not on the screen, which is one as soon as the text is there. */
    private var waitingCause: MoveCause? = null

    /** Whether the text was scrolled since it came to rest. */
    private var hasMoved by mutableStateOf(false)

    /** Whether a pointer is down on the text or the content after it. */
    var isTouched by mutableStateOf(false)
    private var motion: Motion? = null

    val layout: DocumentLayout get() = text.layout

    private val topCover: TopCover by derivedStateOf(structuralEqualityPolicy()) {
        val bar = obscuredEdges().top
        TopCover(screen.area.insetTop, with(screen.density) { bar.height.roundToPx() }, bar.isShown)
    }

    private val endCover: Int by derivedStateOf { shownEnd?.coverFor(topCover.full) ?: topCover.full }

    // Equal views are the same one, so that the strip changes only with the view.
    private val view: StripView by derivedStateOf(structuralEqualityPolicy()) {
        val edges = obscuredEdges()
        val (_, beginning, area, density) = screen
        with(density) {
            val foot = edges.foot.roundToPx()
            StripView(
                height = area.height,
                topCover = topCover.resting,
                bottomCover = maxOf(area.insetBottom, edges.bottom.restingHeight.roundToPx(), foot),
                endCover = foot,
                beginning = beginning.roundToInt(),
                fullTopCover = topCover.full,
                restCover = maxOf(area.insetBottom + spaceBelowText.roundToPx(), foot),
                sectionCover = endCover,
                endFillsScreen = place.endFillsScreen
            )
        }
    }

    /** The lines and the end as they are on the screen. It changes with the layout, the screen, and its edges. */
    val strip: TextStrip by derivedStateOf { TextStrip(text.strip, endHeight.takeIf { hasEnd }, view) }

    /** The distance from the characters of the first line to the top of the screen. */
    private val top: Double by derivedStateOf { strip.topOf(scrolledAnchor ?: jumpAnchor()) }

    /** The distance from the characters of the first line to the top of the screen in whole pixels. */
    val drawnTop: Int by derivedStateOf { top.roundToLong().toInt() }

    /** The distance from the top of the screen to the content after the text. */
    val endTop: Int get() = strip.sectionStart - drawnTop

    override val isEndVisible: Boolean by derivedStateOf { hasEnd && endTop < view.height }

    /** Whether the user is in the content after the text. */
    val isAtEnd: Boolean get() = place.isAtEnd

    /** Whether the last line is shown whole or is above the screen. */
    val isTextEndShown: Boolean by derivedStateOf { strip.showsTextEnd(top) }

    /** The height of the text with the spaces above and below it. */
    val height: Int by derivedStateOf { view.beginning + strip.sectionStart + view.restCover }

    private val stop: Int by derivedStateOf { strip.stopAt(top) }
    private val percent: Int by derivedStateOf { strip.percentAt(top) }

    override val progress: ReadingProgress by derivedStateOf { ReadingProgress.ofLines(stop, percent, strip) }

    /**
     * The part of the content after the text at its top that the edges of the screen cover when the text is scrolled up
     * as far as it goes. It depends neither on the scroll nor on the height of the content.
     */
    val coveredEndTop: Int by derivedStateOf { maxOf(topCover.resting - strip.leastSectionTop, 0) }

    /** Moves the text with a pointer or a fling, down for a positive distance. */
    val scrollable = ScrollableState(::scrollBy)

    override val isMoving: Boolean by derivedStateOf { scrollable.isScrollInProgress || hasMoved }

    /** The distance in pixels from the place at which the first line can be read, and the largest one. */
    val scrolledDistance: Float
        // Screen readers offer to scroll back only from a place that is not the first one.
        get() = maxOf(top - strip.firstLineTop, if (canLeaveEndInPlace) 1.0 else 0.0).toFloat()
    val scrollableDistance: Float
        get() = maxOf((strip.tops.endInclusive - strip.firstLineTop).toFloat(), scrolledDistance)

    /** Whether only a jump took the user to the content after the text, which happens when the text fits the screen. */
    private val canLeaveEndInPlace: Boolean get() = place.isAtEnd && !strip.isAtEnd(top)

    /** The images on the screen. */
    val visibleImages: List<PlacedImage> by derivedStateOf {
        if (text.layout.images.isEmpty()) emptyList() else linesOnScreen().let { lines -> imagesOn(lines) }
    }

    override val lastRest: Any? get() = rest

    override fun placeOn(screen: TextScreen) {
        if (screen == this.screen) return
        val before = this.screen.area
        val coverBefore = topCover.resting
        this.screen = screen
        // The insets of a screen of the same size come and go with the bars of the system.
        if (screen.area.width == before.width && screen.area.height == before.height) return
        jumpCover = jumpCover.onOtherScreen(screen.area.insetTop)
        shownEnd = null
        val edgeMove = topCover.resting - coverBefore
        when (val anchor = scrolledAnchor) {
            is StripAnchor.Line -> scrolledAnchor = anchor.copy(readingEdge = anchor.readingEdge + edgeMove)
            is StripAnchor.AboveBeginning -> scrolledAnchor = anchor.copy(readingEdge = anchor.readingEdge + edgeMove)
            else -> Unit
        }
    }

    /** Keeps the place in which the text is shown. It is called whenever the text is placed. */
    fun keepPlace() {
        jumpCover.show(topCover)
        Snapshot.withoutReadObservation {
            if (!hasMoved) topOfRest = top
            val highest = strip.sectionStart - strip.tops.endInclusive.roundToInt()
            shownEnd = if (isEndVisible && endHeight > 0) ShownEnd(endCover, topCover.full, highest) else null
        }
    }

    /** Shows the same place in [layout]. A scroll goes on. */
    fun replaceLayout(layout: DocumentLayout) {
        val movedBy = top - topOfRest
        text = LaidOutLines(layout)
        val wasMoving = hasMoved
        settle(MoveCause.Relayout)
        if (wasMoving) {
            topOfRest -= movedBy
            hasMoved = true
        }
    }

    /**
     * Puts the text on a screen with [obscuredEdges]. Its motions run in [scope]. [hasEnd] is whether content follows
     * the text, as in [update].
     */
    fun attach(
        scope: CoroutineScope,
        focusRequester: FocusRequester,
        hasEnd: Boolean,
        obscuredEdges: () -> ObscuredEdges
    ) {
        check(this.scope == null) { "The DocumentReaderState is already used by another DocumentReader" }
        this.scope = scope
        this.focusRequester = focusRequester
        this.obscuredEdges = obscuredEdges
        jumpCover = JumpCover()
        update(hasEnd)
        (waitingCause ?: MoveCause.Restore.takeIf { rest == null })?.let(::settle)
    }

    fun detach() {
        settleWhereItIs()
        scope = null
        focusRequester = null
    }

    fun update(hasEnd: Boolean) {
        this.hasEnd = hasEnd
        if (!place.isAtEnd || hasEnd) return
        stopMotion()
        jumpTo(lastStop())
        settle(MoveCause.Relayout)
    }

    private fun lastStop() = Place(positionOfStop(strip.stopCount - 1))

    private fun positionOfStop(stop: Int) = strip.positionOfStop(stop)

    override fun placeAfter(place: Place): Place = this.place

    override fun takeStop(place: Place, before: ReaderStop?, causeOfShowing: MoveCause): ReaderStop? {
        val rest = rest
        if (rest == null || rest === takenRest) return null
        takenRest = rest
        val now = rest.place
        val cause = if (rest.cause.isMove) rest.cause else causeOfShowing
        val isForward =
            when {
                before == null || !cause.isMove -> false
                now.isAtEnd != before.isAtEnd -> now.isAtEnd
                cause == MoveCause.User -> rest.isForward
                else -> now.isAfter(before, layout::lineOf)
            }
        return ReaderStop(
            position = now.position,
            cause = cause,
            isForward = isForward,
            percent = rest.percent,
            isTextEndShown = rest.isTextEndShown,
            isAtEnd = now.isAtEnd
        )
    }

    override fun show(place: Place) {
        stopMotion()
        jumpTo(if (place.isAtEnd && scope != null && !hasEnd) lastStop() else place)
        settle(MoveCause.Jump)
    }

    /** Puts the line of [place] or the end below what covers the top of the screen in the next frame. */
    private fun jumpTo(place: Place) {
        this.place = place
        scrolledAnchor = null
        shownEnd = null
        jumpCover = JumpCover()
    }

    private fun isShown(stop: Int) = !place.isAtEnd && progress.nearest(stop) == progress.stop

    override fun placeOfStop(stop: Int, place: Place): Place = if (isShown(stop)) place else Place(positionOfStop(stop))

    override fun showStop(stop: Int, place: Place) {
        if (!isShown(stop)) return show(place)
        stopMotion()
        settle(MoveCause.Jump)
    }

    override suspend fun move(forward: Boolean): Boolean = moveBy(forward) { strip.pageDistance(it, forward) }

    /**
     * Moves by the [distance] from the target of a running motion, or from the shown place, which is not negative when
     * [forward], and not positive otherwise. It returns when the motion has ended, or false when there is nothing to move
     * to.
     */
    suspend fun moveBy(forward: Boolean, distance: (top: Double) -> Double): Boolean {
        val from = motion?.target ?: top
        val target = (from + distance(from)).coerceIn(strip.tops)
        if (abs(target - from) < STILL) {
            if (forward || !leaveEndInPlace()) return false
            settleWhereItIs()
            return true
        }
        val scope = scope
        if (scope == null) {
            moveTo(target)
            hasMoved = false
        } else {
            scope.launch(start = CoroutineStart.UNDISPATCHED) { animateTo(target) }.join()
        }
        return true
    }

    override suspend fun bringIntoView(line: Int) {
        val rect = layout.lines[line].rect
        val first = rect.top - layout.metrics.annotationBand

        fun distanceFrom(top: Double): Double {
            val origin = originAt(top.roundToLong().toInt()).y
            val above = first + origin - clearArea.top
            val below = rect.bottom + origin - clearArea.bottom
            return if (above < 0) above.toDouble() else maxOf(minOf(below, above), 0f).toDouble()
        }
        val distance = distanceFrom(motion?.target ?: top)
        if (abs(distance) >= STILL) moveBy(forward = distance > 0, ::distanceFrom)
    }

    /** Returns whether [moveBy] has something to move to. */
    fun canMoveBy(forward: Boolean, distance: (top: Double) -> Double): Boolean {
        if (!forward && canLeaveEndInPlace) return true
        val from = motion?.target ?: top
        return abs((from + distance(from)).coerceIn(strip.tops) - from) >= STILL
    }

    private suspend fun animateTo(target: Double) {
        val motion = Motion(target)
        val velocity = this.motion?.velocity ?: 0f
        this.motion = motion
        try {
            scrollable.scroll {
                val start = top
                animate(0f, (target - start).toFloat(), velocity) { value, speed ->
                    moveTo(start + value)
                    motion.velocity = speed
                }
                moveTo(target)
            }
        } finally {
            if (this.motion === motion) this.motion = null
        }
        settleWhereItIs()
    }

    /** Moves by a screen of whole lines without a motion. Returns false when there is nothing to move to. */
    fun jumpByScreen(forward: Boolean): Boolean = jump(forward, strip.pageDistance(top, forward))

    /** Moves by [distance] without a motion. Returns false when there is nothing to move to. */
    fun jumpBy(distance: Float): Boolean = jump(forward = distance > 0, distance.toDouble())

    private fun jump(forward: Boolean, distance: Double): Boolean {
        stopMotion()
        val hasMoved = moveTo(top + distance) || (!forward && leaveEndInPlace())
        settleWhereItIs()
        return hasMoved
    }

    override fun settleNow() {
        val target = motion?.target ?: return
        stopMotion()
        moveTo(target)
        settle(MoveCause.User)
    }

    /** Reports the place that a scroll has reached so far. */
    fun settleWhereItIs() {
        if (hasMoved) settle(MoveCause.User)
    }

    override fun requestFocus() {
        focusRequester?.requestFocus()
    }

    override val layoutOrigin: Offset? get() = if (layout.isBlank) null else originAt(drawnTop)

    override val clearArea: Rect
        get() = strip.clearLines.run { Rect(0f, start, screen.area.width.toFloat(), endInclusive) }

    /**
     * Scrolls with [speed] in pixels per second until it is cancelled, and calls [onScrolled] after each step. It ends
     * at the first and the last line, before the content after the text.
     */
    suspend fun scrollWhile(speed: () -> Float, onScrolled: () -> Unit) {
        scrollable.scroll(MutatePriority.UserInput) {
            var before = withFrameNanos { it }
            do {
                val now = withFrameNanos { it }
                val target = top + speed() * (now - before) / 1e9
                before = now
                val end = target.coerceIn(minOf(top, strip.firstLineTop), maxOf(top, strip.lastLineTop))
                moveTo(end)
                onScrolled()
            } while (end == target)
        }
    }

    override fun visibleText(): VisibleText? = VisibleText.of(layout, linesOnScreen(), originAt(drawnTop))

    /** Returns the lines that screen readers read, which nothing covers. */
    fun readableLines(): IntRange =
        if (layout.isBlank) IntRange.EMPTY else text.linesOf(strip.spokenLines(drawnTop.toDouble()))

    /** Returns the lines of which a part is on the screen. */
    private fun linesOnScreen(): IntRange {
        if (layout.isBlank) return IntRange.EMPTY
        val top = drawnTop + text.start
        val lines = layout.linesBetween(top, top + view.height)
        // The content after the text covers the empty lines at the end.
        return lines.first..minOf(lines.last, text.count - 1)
    }

    private fun imagesOn(lines: IntRange) = layout.images.filter { it.line in lines }

    /** Returns the place of the origin of the layout when the top of the screen is at [top]. */
    fun originAt(top: Int): Offset = Offset(screen.left, -(top + text.start))

    /** Returns the distance that a fling moves which would move by [distance]. See [TextStrip.flingEnd]. */
    fun flingDistance(distance: Float, continues: Boolean): Float =
        (strip.flingEnd(top, top + distance, continues) - top).toFloat()

    /** Reports the place where the text rests after each scroll, until it is cancelled. */
    suspend fun followScrolls() {
        snapshotFlow { hasMoved && !scrollable.isScrollInProgress && !isTouched }.collectLatest { rests ->
            if (!rests) return@collectLatest
            // A fling starts after the drag before it has ended. That of a part of the content moves the text by steps.
            do {
                val before = top
                repeat(2) { withFrameNanos {} }
            } while (top != before)
            settleWhereItIs()
        }
    }

    private fun scrollBy(delta: Float): Float {
        val before = top
        if (!moveTo(before + delta) && delta < 0) leaveEndInPlace()
        return if (top == before + delta) delta else (top - before).toFloat()
    }

    /** Scrolls to [target], or as far as the text goes. Returns false when it is there. */
    private fun moveTo(target: Double): Boolean {
        val after = target.coerceIn(strip.tops)
        if (after == top) return false
        rememberScrollTo(after)
        return true
    }

    private fun rememberScrollTo(top: Double) {
        scrolledAnchor = strip.anchorAt(top)
        place = placeAt(top)
        if (!isEndVisible) place = place.copy(endFillsScreen = false)
        hasMoved = true
    }

    /**
     * Takes the user back to the text from an end that only a jump reaches, where no distance is left to scroll. Returns
     * false anywhere else.
     */
    private fun leaveEndInPlace(): Boolean {
        if (!canLeaveEndInPlace) return false
        rememberScrollTo(top)
        return true
    }

    /** Returns the place at [top]. A position that is asked for stays until another line is read. */
    private fun placeAt(top: Double): Place {
        val isAtEnd = strip.isAtEnd(top)
        val start = strip.positionAt(top)
        val keeps =
            if (isAtEnd) place.isAtEnd else text.strip.run { lineOf(place.position) == lineOf(start) }
        return place.copy(position = if (keeps || layout.isBlank) place.position else start, isAtEnd = isAtEnd)
    }

    private fun jumpAnchor(): StripAnchor {
        val cover = jumpCover.resolve(topCover)
        return when {
            place.isAtEnd -> StripAnchor.End
            !cover.isShown && text.strip.lineOf(place.position) == 0 -> StripAnchor.Beginning
            else -> StripAnchor.LineStart(place.position, cover.resting)
        }
    }

    /** Ends a scroll or a drag that is going on. */
    private fun stopMotion() {
        motion = null
        if (!scrollable.isScrollInProgress) return
        scope?.launch(start = CoroutineStart.UNDISPATCHED) { scrollable.scroll(MutatePriority.PreventUserInput) {} }
    }

    private fun settle(cause: MoveCause) {
        hasMoved = false
        waitingCause = cause.takeIf { scope == null }
        if (scope == null) return
        rest = Rest(place, cause, isForward = top > topOfRest, percent, isTextEndShown)
        topOfRest = top
    }
}

/** The distance in pixels below which nothing moves. */
private const val STILL = 0.5

/** The lines of [layout] as a [TextStrip] needs them. */
private class LaidOutLines(val layout: DocumentLayout) {
    /** The number of lines up to the last one that shows something. */
    val count: Int = if (layout.isBlank) 0 else layout.lineCountWithoutEmptyEnd()

    /** The lines of the layout that make up each line of [strip], which are several beside a heading and in a table. */
    private val groups: List<IntRange> = if (layout.isBlank) emptyList() else layout.groupsBelowEachOther(count)

    /** The distance from the top of the layout to the characters of the first line. */
    val start: Float = groups.firstOrNull()?.minOf { layout.lines[it].rect.top } ?: 0f

    val strip: StripLines = if (layout.isBlank) blank else stripOf(layout)

    private fun stripOf(layout: DocumentLayout): StripLines {
        val lines = layout.lines
        val withOuterAnnotations = layout.linesWith { it.ruby != null && it.emphasis != null }
        val underlined = layout.linesWith { it.underline != null }
        val bandOf = { line: Int -> (lines[line].rect.top - start).toDouble() - layout.annotationBandOf(lines[line]) }
        val bottomOf = { line: Int ->
            val bottom = (lines[line].rect.bottom - start).toDouble()
            // The underline of the last line is inside of the layout.
            val hasSpace = line in underlined && line < lines.lastIndex
            if (hasSpace) bottom + lines[line].rect.height() * UNDERLINE_SPACE else bottom
        }
        val eachOf = { value: (IntRange) -> Double -> DoubleArray(groups.size) { value(groups[it]) } }
        return StripLines(
            count = groups.size,
            startOf = { group ->
                val line = groups[group].firstOrNull { !lines[it].isRepeated } ?: groups[group].first
                lines[line].range.start
            },
            lineOf = { position ->
                val line = minOf(layout.lineOf(position) ?: 0, count - 1)
                groups.binarySearch { if (line in it) 0 else it.first.compareTo(line) }
            },
            bands = eachOf { it.minOf(bandOf) },
            tops = eachOf { group -> group.minOf { (lines[it].rect.top - start).toDouble() } },
            bottoms = eachOf { bottomOf(it.last) },
            headingBottoms = eachOf { it.maxOf(bottomOf) },
            hasOuterAnnotations = { group -> groups[group].any { it in withOuterAnnotations } }
        )
    }

    /** Returns the lines of the layout that make up the [lines] of [strip]. */
    fun linesOf(lines: IntRange): IntRange =
        if (lines.isEmpty()) IntRange.EMPTY else groups[lines.first].first..groups[lines.last].last

    private companion object {
        /** One line without a height, which stands for a text with nothing to draw. */
        val blank =
            StripLines(1, { TextPosition.Start }, { 0 }, doubleArrayOf(0.0), doubleArrayOf(0.0), doubleArrayOf(0.0))
    }
}

/**
 * Returns the first [count] lines in groups that start below each other. The lines of a heading are in one group with
 * the first line beside it, those of a row of a table are in one, and each other line is alone.
 */
private fun DocumentLayout.groupsBelowEachOther(count: Int): List<IntRange> = buildList {
    var end = count - 1
    var topBelow = Float.POSITIVE_INFINITY
    for (line in count - 1 downTo 0) {
        val isBesideNext =
            (line < end && isInRowOfNext(line)) || (isOfCutIn(line) && topBelow < lines[line].rect.bottom)
        if (!isBesideNext && line < end) {
            add(line + 1..end)
            end = line
        }
        topBelow = minOf(topBelow, lines[line].rect.top)
    }
    if (count > 0) add(0..end)
}.asReversed()

/** Returns whether [line] is of a paragraph that other lines can stand beside. */
private fun DocumentLayout.isOfCutIn(line: Int): Boolean =
    (document.blockAt(lines[line].range.start) as? Block.Paragraph)?.format?.isCutIn == true

/**
 * Returns whether [line] and the next one are in the same row of a table. When the columns do not fit beside each other,
 * the next ones start below the lines of the row before them.
 */
private fun DocumentLayout.isInRowOfNext(line: Int): Boolean {
    val next = lines[line + 1]
    if (next.block != lines[line].block || next.note != lines[line].note) return false
    val cell = partOf(line)?.cell ?: return false
    val nextCell = partOf(line + 1)?.cell ?: return false
    val isBeside = cell.start == nextCell.start || next.rect.top < lines[line].rect.bottom
    return cell.row == nextCell.row && isBeside
}

/** The height of the space for an underline below a line, in relation to that of its characters. */
internal const val UNDERLINE_SPACE = 0.1

/** Returns the number of lines up to the last one that shows something, or of all lines when none does. */
private fun DocumentLayout.lineCountWithoutEmptyEnd(): Int {
    val last = lines.indices.reversed().firstOrNull { showsSomething(it) } ?: lines.lastIndex
    return last + 1
}

private fun DocumentLayout.showsSomething(line: Int): Boolean =
    when (val block = document.blockAt(lines[line].range.start)) {
        is Block.PageBreak -> false

        is Block.Paragraph -> {
            val text = textOn(line)
            block.showsSomething(text.first, text.last + 1) || images.any { it.line == line } ||
                noteMarks.any { it.line == line && it.mark.text.isNotBlank() }
        }

        else -> true
    }

/** Returns whether the characters from [start] to [end] or their decorations are visible. */
private fun Block.Paragraph.showsSomething(start: Int, end: Int): Boolean =
    text.substring(start, end).codePoints().anyMatch { it.isVisible() } ||
        runs.any { it.start < end && it.end > start && (it.underline != null || it.ruby != null) }

private fun Int.isVisible(): Boolean =
    !Character.isWhitespace(this) && !Character.isSpaceChar(this) && !Character.isISOControl(this) &&
        !UCharacter.hasBinaryProperty(this, UProperty.DEFAULT_IGNORABLE_CODE_POINT)

/** Returns the height of the annotations above [line], which is in proportion to its largest character. */
private fun DocumentLayout.annotationBandOf(line: LayoutLine): Double = when {
    document.blockAt(line.range.start) is Block.Image -> 0.0
    else -> line.rect.height().toDouble() * metrics.annotationBand / metrics.characterBand
}

/** Returns the lines with a character of a run that [matches]. A ruby with an emphasis mark fills the band of its line. */
private fun DocumentLayout.linesWith(matches: (TextRun) -> Boolean): Set<Int> {
    val runsOf = IdentityHashMap<Block.Paragraph, List<TextRun>>()
    return lines.indices.filterTo(mutableSetOf()) { line ->
        val paragraph = partOf(line)?.paragraph ?: return@filterTo false
        val runs = runsOf.getOrPut(paragraph) { paragraph.runs.filter { it.start < it.end && matches(it) } }
        runs.isNotEmpty() && textOn(line).let { text -> runs.any { it.start <= text.last && it.end > text.first } }
    }
}

/** Returns the offsets of the characters on [line] in its paragraph or its cell. */
private fun DocumentLayout.textOn(line: Int): IntRange {
    val whole = checkNotNull(partOf(line)).range
    val text = lines[line].range
    return text.start.offset - whole.start.offset until minOf(text.end, whole.end).offset - whole.start.offset
}
