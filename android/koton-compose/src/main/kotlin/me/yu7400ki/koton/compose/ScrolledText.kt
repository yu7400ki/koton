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

/** The distance from the part that covers the top of the screen to the line that is read. */
internal val readingGap = 8.dp

/** The height over which the text fades out above the space for a line of the app at the foot. */
internal val footFadeHeight = 16.dp

/** The space below a text that nothing follows. */
private val spaceBelowText = 32.dp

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
     * What stays on the screen. After a jump, it is a line or the end, which follows the edges of the screen. After a
     * scroll, it is a place that does not depend on them.
     */
    private var anchor: StripAnchor by mutableStateOf(anchorOf(initialPlace))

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

    // Equal views are the same one, so that the strip changes only with the view.
    private val view: StripView by derivedStateOf(structuralEqualityPolicy()) {
        val edges = obscuredEdges()
        val (_, beginning, area, density) = screen
        with(density) {
            val topCover = maxOf(area.insetTop, edges.top.roundToPx())
            val foot = edges.foot.roundToPx()
            StripView(
                height = area.height,
                topCover = topCover,
                readingEdge = topCover + readingGap.roundToPx(),
                bottomCover =
                    maxOf(
                        area.insetBottom,
                        edges.bottom.roundToPx(),
                        if (foot > 0) foot + footFadeHeight.roundToPx() else 0
                    ),
                endCover = foot,
                beginning = beginning.roundToInt(),
                restCover = maxOf(area.insetBottom + spaceBelowText.roundToPx(), foot),
                endFillsScreen = place.endFillsScreen
            )
        }
    }

    /** The lines and the end as they are on the screen. It changes with the layout, the screen, and its edges. */
    val strip: TextStrip by derivedStateOf { TextStrip(text.strip, endHeight.takeIf { hasEnd }, view) }

    /** The distance from the characters of the first line to the top of the screen. */
    private val top: Double by derivedStateOf { strip.topOf(anchor) }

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

    /** The part of the content after the text at its top that the edges of the screen cover when it is opened. */
    val coveredEndTop: Int by derivedStateOf { view.topCover - strip.openedSectionTop }

    val endFillsScreen: Boolean get() = place.endFillsScreen

    /** Moves the text with a pointer or a fling, down for a positive distance. */
    val scrollable = ScrollableState(::scrollBy)

    override val isMoving: Boolean by derivedStateOf { scrollable.isScrollInProgress || hasMoved }

    /** The distance from the beginning of the text in pixels, and the largest one. */
    val scrolledDistance: Float get() = (top - strip.tops.start).toFloat()
    val scrollableDistance: Float get() = strip.tops.run { endInclusive - start }.toFloat()

    /** The images on the screen. */
    val visibleImages: List<PlacedImage> by derivedStateOf {
        if (text.layout.images.isEmpty()) emptyList() else linesOnScreen().let { lines -> imagesOn(lines) }
    }

    override val lastRest: Any? get() = rest

    override fun placeOn(screen: TextScreen) {
        if (screen == this.screen) return
        val hasOtherInset = screen.area.insetTop != this.screen.area.insetTop
        this.screen = screen
        val line = anchor as? StripAnchor.Line
        if (hasOtherInset && line != null) anchor = line.copy(readingEdge = view.readingEdge)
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
        place = lastStop()
        anchor = anchorOf(place)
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
        val shown = if (place.isAtEnd && scope != null && !hasEnd) lastStop() else place
        this.place = shown
        anchor = anchorOf(shown)
        settle(MoveCause.Jump)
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

    /** Returns where the first line that starts in [range] on the screen does, or null while the text moves. */
    fun restingLineStart(range: ClosedFloatingPointRange<Float>): Float? =
        if (isMoving) null else strip.lineStartIn(drawnTop.toDouble(), range.toDouble())?.toFloat()

    /** Returns where the last line that ends in [range] on the screen does, or null while the text moves. */
    fun restingLineEnd(range: ClosedFloatingPointRange<Float>): Float? =
        if (isMoving) null else strip.lineEndIn(drawnTop.toDouble(), range.toDouble())?.toFloat()

    private fun ClosedFloatingPointRange<Float>.toDouble() = start.toDouble()..endInclusive.toDouble()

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
        anchor = strip.anchorAt(after)
        place = placeAt(after)
        if (!isEndVisible) place = place.copy(endFillsScreen = false)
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

    private fun anchorOf(place: Place) =
        if (place.isAtEnd) StripAnchor.SectionStart else StripAnchor.LineStart(place.position)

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
private const val UNDERLINE_SPACE = 0.1

/** Returns the height of the annotations above [line], which is in proportion to its largest character. */
private fun DocumentLayout.annotationBandOf(line: LayoutLine): Double = when {
    document.blocks[line.block] is Block.Image -> 0.0
    else -> line.rect.height().toDouble() * metrics.annotationBand / metrics.characterBand
}

/** Returns the lines with a character of a run that [matches]. A ruby with an emphasis mark fills the band of its line. */
private fun DocumentLayout.linesWith(matches: (TextRun) -> Boolean): Set<Int> = buildSet {
    document.blocks.forEachIndexed { block, content ->
        if (content !is Block.Paragraph) return@forEachIndexed
        for (run in content.runs) {
            if (!matches(run) || run.start == run.end) continue
            val first = lineOf(TextPosition(block, run.start)) ?: continue
            val last = lineOf(TextPosition(block, run.end - 1)) ?: continue
            addAll(first..last)
        }
    }
}
