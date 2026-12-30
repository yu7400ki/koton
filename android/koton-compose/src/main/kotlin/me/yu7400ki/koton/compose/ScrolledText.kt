package me.yu7400ki.koton.compose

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
import androidx.compose.ui.unit.dp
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

    /** The height that is covered while the bar is shown. The content after the text is opened below it. */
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
    fun isFollowing(current: TopCover): Boolean = shown?.let { follows && it.isShown == current.isShown } ?: true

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

    /**
     * The distance from the top of the screen at which a jump opened the content after the text. It is null when a scroll
     * brought that content to the screen, and until its height is known.
     */
    private var openedEndTop: Int? by mutableStateOf(null)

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

    private val stop: Int by derivedStateOf { strip.stopAt(top) }
    private val percent: Int by derivedStateOf { strip.percentAt(top) }

    override val progress: ReadingProgress by derivedStateOf { ReadingProgress.ofLines(stop, percent, strip) }

    /**
     * The part of the content after the text at its top that the edges of the screen cover where it was opened, or would
     * be opened. A scroll does not change it.
     */
    val coveredEndTop: Int by derivedStateOf {
        val cover = if (isAtOpenedEnd) jumpCover.resolve(topCover) else topCover
        val opened = openedEndTop.takeUnless { isAtOpenedEnd && jumpCover.isFollowing(topCover) }
        maxOf(topCover.resting - (opened ?: strip.openedSectionTop(cover.full)), 0)
    }

    /** Whether the content after the text is where a jump put it. */
    private val isAtOpenedEnd: Boolean get() = place.isAtEnd && scrolledAnchor == null

    val endFillsScreen: Boolean get() = place.endFillsScreen

    /** Moves the text with a pointer or a fling, down for a positive distance. */
    val scrollable = ScrollableState(::scrollBy)

    override val isMoving: Boolean by derivedStateOf { scrollable.isScrollInProgress || hasMoved }

    /** The distance in pixels from the place at which the first line can be read, and the largest one. */
    val scrolledDistance: Float get() = maxOf(top - strip.firstLineTop, 0.0).toFloat()
    val scrollableDistance: Float get() = (strip.tops.endInclusive - strip.firstLineTop).toFloat()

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
        openedEndTop = null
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
            if (isAtOpenedEnd && hasEnd && endHeight > 0) keepOpenedEnd()
        }
    }

    /** Keeps where the content after the text is opened. That changes with the height of the bar until the bar moves. */
    private fun keepOpenedEnd() {
        val follows = jumpCover.isFollowing(topCover)
        if (openedEndTop != null && !follows) return
        // The content has room for the covered part, which must not depend on the height of the content.
        openedEndTop = if (follows && coveredEndTop > 0) topCover.resting - coveredEndTop else endTop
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
        if (rest == null) settle(MoveCause.Restore)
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

    override fun takeStop(place: Place, before: ReaderStop?): ReaderStop? {
        val rest = rest
        if (rest == null || rest === takenRest) return null
        takenRest = rest
        val now = rest.place
        val isForward =
            when {
                before == null || !rest.cause.isMove -> false
                now.isAtEnd != before.isAtEnd -> now.isAtEnd
                rest.cause == MoveCause.User -> rest.isForward
                else -> now.isAfter(before, layout::lineOf)
            }
        return ReaderStop(
            position = now.position,
            cause = reportedCause(rest.cause, before),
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
        openedEndTop = null
        jumpCover = JumpCover()
    }

    private fun isShown(stop: Int) = !place.isAtEnd && progress.nearest(stop) == progress.stop

    override fun placeOfStop(stop: Int, place: Place): Place = if (isShown(stop)) place else Place(positionOfStop(stop))

    override fun showStop(stop: Int, place: Place) {
        if (!isShown(stop)) return show(place)
        stopMotion()
        settle(MoveCause.Jump)
    }

    override suspend fun move(forward: Boolean): Boolean = moveBy { strip.pageDistance(it, forward) }

    /**
     * Moves by the [distance] from the target of a running motion, or from the shown place. It returns when the motion
     * has ended, or false when there is nothing to move to.
     */
    suspend fun moveBy(distance: (top: Double) -> Double): Boolean {
        val from = motion?.target ?: top
        val target = (from + distance(from)).coerceIn(strip.tops)
        if (abs(target - from) < STILL) return false
        val scope = scope
        if (scope == null) {
            moveTo(target)
            hasMoved = false
        } else {
            scope.launch(start = CoroutineStart.UNDISPATCHED) { animateTo(target) }.join()
        }
        return true
    }

    /** Returns whether [distance] moves the text from the target of a running motion, or from the shown place. */
    fun canMoveBy(distance: (top: Double) -> Double): Boolean {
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
    fun jumpByScreen(forward: Boolean): Boolean = jumpBy(strip.pageDistance(top, forward).toFloat())

    /** Moves by [distance] without a motion. Returns false when there is nothing to move to. */
    fun jumpBy(distance: Float): Boolean {
        stopMotion()
        val before = top
        moveTo(before + distance)
        settleWhereItIs()
        return top != before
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

    override fun visibleText(): VisibleText? = VisibleText.of(layout, linesOnScreen(), originAt(drawnTop))

    /** Returns the lines that screen readers read, which nothing covers. */
    fun readableLines(): IntRange = if (layout.isBlank) IntRange.EMPTY else strip.spokenLines(drawnTop.toDouble())

    /** Returns the lines of which a part is on the screen. */
    private fun linesOnScreen(): IntRange {
        if (layout.isBlank) return IntRange.EMPTY
        val top = drawnTop + text.start
        return layout.linesBetween(top, top + view.height)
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
        moveTo(before + delta)
        return if (top == before + delta) delta else (top - before).toFloat()
    }

    private fun moveTo(target: Double) {
        val after = target.coerceIn(strip.tops)
        if (after == top) return
        scrolledAnchor = strip.anchorAt(after)
        place = placeAt(after)
        if (!isEndVisible) {
            place = place.copy(endFillsScreen = false)
            openedEndTop = null
        }
        hasMoved = true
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
            place.isAtEnd -> {
                // The content can grow with the space that the bar covers.
                val opened = openedEndTop.takeUnless { jumpCover.isFollowing(topCover) }
                StripAnchor.SectionStart(opened ?: cover.full)
            }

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
        if (scope == null) return
        rest = Rest(place, cause, isForward = top > topOfRest, percent, isTextEndShown)
        topOfRest = top
    }
}

/** The distance in pixels below which nothing moves. */
private const val STILL = 0.5

/** The lines of [layout] as a [TextStrip] needs them. */
private class LaidOutLines(val layout: DocumentLayout) {
    /** The distance from the top of the layout to the characters of the first line. */
    val start: Float = if (layout.isBlank) 0f else layout.lines[0].rect.top

    val strip: StripLines = if (layout.isBlank) blank else stripOf(layout)

    private fun stripOf(layout: DocumentLayout): StripLines {
        val lines = layout.lines
        val withOuterAnnotations = layout.linesWith { it.ruby != null && it.emphasis != null }
        val underlined = layout.linesWith { it.underline != null }
        return StripLines(
            count = lines.size,
            startOf = { lines[it].range.start },
            lineOf = { layout.lineOf(it) ?: 0 },
            bands =
                DoubleArray(lines.size) {
                    (lines[it].rect.top - start).toDouble() - layout.annotationBandOf(lines[it])
                },
            tops = DoubleArray(lines.size) { (lines[it].rect.top - start).toDouble() },
            bottoms =
                DoubleArray(lines.size) {
                    val bottom = (lines[it].rect.bottom - start).toDouble()
                    // The underline of the last line is inside of the layout.
                    val hasSpace = it in underlined && it < lines.lastIndex
                    if (hasSpace) bottom + lines[it].rect.height() * UNDERLINE_SPACE else bottom
                },
            hasOuterAnnotations = { it in withOuterAnnotations }
        )
    }

    private companion object {
        /** One line without a height, which stands for a text with nothing to draw. */
        val blank =
            StripLines(1, { TextPosition.Start }, { 0 }, doubleArrayOf(0.0), doubleArrayOf(0.0), doubleArrayOf(0.0))
    }
}

/** The height of the space for an underline below a line, in relation to that of its characters. */
internal const val UNDERLINE_SPACE = 0.1

/** Returns the height of the annotations above [line], which is in proportion to its largest character. */
private fun DocumentLayout.annotationBandOf(line: LayoutLine): Double = when {
    document.blockAt(line.range.start) is Block.Image -> 0.0
    else -> line.rect.height().toDouble() * metrics.annotationBand / metrics.characterBand
}

/** Returns the lines with a character of a run that [matches]. A ruby with an emphasis mark fills the band of its line. */
private fun DocumentLayout.linesWith(matches: (TextRun) -> Boolean): Set<Int> = buildSet {
    for (note in listOf(null) + document.notes.indices) {
        document.blocksIn(note).orEmpty().forEachIndexed { block, content ->
            if (content !is Block.Paragraph) return@forEachIndexed
            for (run in content.runs) {
                if (!matches(run) || run.start == run.end) continue
                val first = lineOf(TextPosition(block, run.start, note)) ?: continue
                val last = lineOf(TextPosition(block, run.end - 1, note)) ?: continue
                // The lines between two of a paragraph can be those of notes, and a hidden note has none.
                addAll((first..last).filter { lines[it].note == note })
            }
        }
    }
}
