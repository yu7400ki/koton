package me.yu7400ki.koton.compose

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusTarget
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.ScrollAxisRange
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.getScrollViewportLength
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.scrollBy
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.traversalIndex
import androidx.compose.ui.semantics.verticalScrollAxisRange
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.round
import androidx.lifecycle.compose.LifecycleResumeEffect
import kotlin.math.abs
import kotlinx.coroutines.flow.filterNotNull
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.DocumentPainter
import me.yu7400ki.koton.TextParts as PaintedParts
import me.yu7400ki.koton.pager.ReaderPagerLabels

/** The lines of [text], which [state] follows, and [end] below them. */
@Composable
internal fun ReaderScroll(
    state: DocumentReaderState,
    text: ScrolledText,
    look: TextLook,
    insets: WindowInsets,
    labels: ReaderPagerLabels,
    onCenterTap: (() -> Unit)?,
    end: (@Composable EndScope.() -> Unit)?
) {
    val focusRequester = remember { FocusRequester() }
    val scope = rememberCoroutineScope()
    val obscuredEdges by rememberUpdatedState(look.obscuredEdges)
    val hasEnd = end != null
    DisposableEffect(text) {
        text.attach(scope, focusRequester, hasEnd) { obscuredEdges() }
        onDispose { text.detach() }
    }
    SideEffect { text.update(hasEnd) }
    LifecycleResumeEffect(text) {
        onPauseOrDispose { text.settleWhereItIs() }
    }
    LaunchedEffect(text) { text.followScrolls() }
    LaunchedEffect(Unit) { focusRequester.requestFocus() }

    val centerButton: @Composable (Modifier) -> Unit = { modifier ->
        if (onCenterTap != null) CenterButton(labels, onCenterTap, modifier)
    }
    val endScope = rememberStripEndScope(state, text, look.obscuredEdges, centerButton)
    Box(
        Modifier
            .fillMaxSize()
            .clipToBounds()
            .scrollsTextByKeys(text, onPress = onCenterTap)
            .focusRequester(focusRequester)
            .focusTarget()
            .scrollsText(text)
            .tapsText {
                focusRequester.requestFocus()
                onCenterTap?.invoke()
                onCenterTap != null
            }.semantics { isTraversalGroup = true }
    ) {
        // Screen readers find what is placed last, so the text is above the button.
        if (!endScope.hasButtons) centerButton(Modifier.fillMaxSize().padding(insets.asPaddingValues()))
        StripDrawing(text, look)
        StripParts(state, text, look, end = end?.let { content -> { Box(endScope.area) { endScope.content() } } })
    }
}

/** The button that stands for a tap on the text. */
@Composable
private fun CenterButton(labels: ReaderPagerLabels, onPress: () -> Unit, modifier: Modifier) {
    val label = labels.center ?: stringResource(R.string.koton_compose_center)
    Spacer(
        modifier.semantics {
            traversalIndex = 1f
            role = Role.Button
            contentDescription = label
            onClick {
                onPress()
                true
            }
        }
    )
}

/** Draws the characters of [text] on the screen and what is behind them. */
@Composable
private fun StripDrawing(text: ScrolledText, look: TextLook) {
    val painter = remember(look.colors) { DocumentPainter(look.colors.text.toArgb()) }
    Spacer(
        Modifier.fillMaxSize().graphicsLayer().drawBehind {
            val visible = text.visibleText() ?: return@drawBehind
            look.drawBehindText(this, visible)
            val bottomEdge = bottomEdgeOf(text, look.obscuredEdges())
            val annotationAlpha = { line: Int ->
                val rect = visible.layout.lines[line].rect
                bottomEdge?.annotationAlpha(rect.top + visible.origin.y, rect.bottom + visible.origin.y) ?: 1f
            }
            val first = visible.lines.first
            val whole = first..(visible.lines.lastOrNull { annotationAlpha(it) == 1f } ?: (first - 1))
            drawText(visible) {
                painter.draw(it, visible.layout, visible.lines, PaintedParts.Body)
                painter.draw(it, visible.layout, whole, PaintedParts.Annotations)
                for (line in whole.last + 1..visible.lines.last) {
                    painter.draw(it, visible.layout, line..line, PaintedParts.Annotations, annotationAlpha(line))
                }
            }
        }
    )
}

/** Where the area of [StripParts] starts, in pixels from the characters of the first line. */
private class PartsOrigin {
    var place = IntOffset.Zero
}

/**
 * The images of [text], what screen readers read of it, and [end] after it, with the page over the edges of the screen.
 *
 * A scroll moves the area that has them all, and leaves the edges in their places. Screen readers scroll that area,
 * which leaves the margins of the text to the button.
 */
@Composable
private fun StripParts(state: DocumentReaderState, text: ScrolledText, look: TextLook, end: (@Composable () -> Unit)?) {
    val readable = rememberReadableText(text)
    val paragraphs = remember(readable) { readable?.spokenParts().orEmpty() }
    val readableImages = remember(readable) { readable?.images().orEmpty() }
    // In the content after the text, that is what a screen reader goes on with.
    val reading =
        if (readable == null || text.isAtEnd) {
            Reading(paragraphs)
        } else {
            readingOf(paragraphs, readableImages, look, readable.bounds(), readable.lines.first)
        }
    val spoken = reading.parts
    val origin = text.originAt(0)
    val images = text.visibleImages.map { it.placedFrom(origin) }
    val bounds = spoken.map { it.bounds } + images.map { it.bounds }
    // The parts are read before the button, which has an order of 1.
    val order = { line: Int -> (line - text.layout.lines.size).toFloat() }
    val areaOrigin = remember { PartsOrigin() }
    Layout(
        contents =
            listOf(
                {
                    for (part in spoken) key(part.firstLine) { SpokenText(part, order(part.firstLine)) }
                    for (placed in images) {
                        // An image that is cut is read when it is whole.
                        val isRead = readable != null && placed.line in readable.lines
                        key(placed.line) {
                            val semantics = if (isRead) Modifier else Modifier.clearAndSetSemantics { }
                            Box(semantics, propagateMinConstraints = true) {
                                VisibleImage(
                                    placed.image,
                                    reading.nameOf(placed.image),
                                    look,
                                    order(placed.line),
                                    Modifier
                                )
                            }
                        }
                    }
                },
                { TopEdge(text, look) },
                { if (end != null && text.isEndVisible) end() },
                { if (!text.isAtEnd) BottomEdge(text, look) }
            ),
        modifier =
            Modifier
                .layout { measurable, constraints ->
                    // A part that is larger than its limit would be placed in the middle of it.
                    val placeable = measurable.measure(Constraints())
                    layout(constraints.maxWidth, constraints.maxHeight) {
                        placeable.place(areaOrigin.place - IntOffset(0, text.drawnTop))
                    }
                }.scrollsForScreenReaders(state, text)
    ) { (parts, topEdge, endParts, bottomEdge), _ ->
        val (width, height) = state.area
        val screen = Constraints.fixed(width, height)
        val endPlaceable = endParts.firstOrNull()?.measure(text.endConstraints(width, height))
        endPlaceable?.let { text.endHeight = it.height }
        val endTop = IntOffset(0, text.strip.sectionStart)
        val endBounds = endPlaceable?.let { IntRect(endTop, IntSize(it.width, it.height)) }
        val partPlaceables = parts.mapIndexed { index, part -> part.measure(bounds[index].toConstraints()) }
        val topPlaceable = topEdge.single().measure(screen)
        val bottomPlaceable = bottomEdge.firstOrNull()?.measure(screen)

        val area = (bounds + listOfNotNull(endBounds)).reduceOrNull(IntRect::union) ?: IntRect.Zero
        areaOrigin.place = area.topLeft
        layout(area.width.coerceIn(0, MAX_AREA), area.height.coerceIn(0, MAX_AREA)) {
            val screenTop = IntOffset(0, text.drawnTop) - area.topLeft
            partPlaceables.forEachIndexed { index, part -> part.place(bounds[index].topLeft - area.topLeft) }
            topPlaceable.place(screenTop)
            endPlaceable?.place(endTop - area.topLeft)
            bottomPlaceable?.place(screenTop)
        }
    }
}

/** The largest width and height of a part of a layout. */
private const val MAX_AREA = (1 shl 24) - 1

/** Returns the limits of the content after the text on a screen of [width] and [height]. */
private fun ScrolledText.endConstraints(width: Int, height: Int): Constraints {
    // The height has a limit, so that the content can scroll by itself.
    val minHeight = if (endFillsScreen) height else minOf(height / 2 + 1, height)
    return Constraints(width, width, minHeight, height)
}

/** Lines of [layout] that can be read. */
private data class Readable(val layout: DocumentLayout, val lines: IntRange, val origin: Offset)

/** Remembers what screen readers read of [text] where it rested last, or null before it did. */
@Composable
private fun rememberReadableText(text: ScrolledText): VisibleText? {
    var readable: VisibleText? by remember(text) { mutableStateOf(null) }
    LaunchedEffect(text) {
        snapshotFlow { if (text.isMoving) null else Readable(text.layout, text.readableLines(), text.originAt(0)) }
            .filterNotNull()
            .collect { readable = VisibleText.of(it.layout, it.lines, it.origin) }
    }
    return readable
}

/**
 * Offers the scrolls of [text] to screen readers. One that reaches the last part of the text scrolls with them and
 * goes on. A distance of the whole screen stands for a screen of whole lines.
 */
private fun Modifier.scrollsForScreenReaders(state: DocumentReaderState, text: ScrolledText): Modifier = semantics {
    isTraversalGroup = true
    traversalIndex = -1f
    verticalScrollAxisRange =
        ScrollAxisRange(value = { text.scrolledDistance }, maxValue = { text.scrollableDistance })
    getScrollViewportLength { state.area.height.toFloat() }
    scrollBy { _, distance ->
        if (abs(distance) >= state.area.height) text.jumpByScreen(forward = distance > 0) else text.jumpBy(distance)
    }
}

@Composable
private fun rememberStripEndScope(
    state: DocumentReaderState,
    text: ScrolledText,
    obscuredEdges: () -> ObscuredEdges,
    centerButton: @Composable (Modifier) -> Unit
): StripEndScope {
    val density = LocalDensity.current
    val button = rememberUpdatedState(centerButton)
    val edges by rememberUpdatedState(obscuredEdges)
    val scope = remember(state, text, density) { StripEndScope(state, text, density, button) }
    LaunchedEffect(scope) {
        snapshotFlow { if (edges().isSettled) text.coveredEndTop else null }
            .filterNotNull()
            .collect { scope.coveredHeight = it }
    }
    return scope
}

/** The place of an end below [text]. [button] stands for a tap on the text. */
private class StripEndScope(
    private val state: DocumentReaderState,
    private val text: ScrolledText,
    private val density: Density,
    private val button: State<@Composable (Modifier) -> Unit>
) : EndScope {
    private var size by mutableStateOf(IntSize.Zero)
    private var coordinates: LayoutCoordinates? = null
    private var buttonCount by mutableIntStateOf(0)

    /** The height that the edges cover at the top of the content when nothing moves. */
    var coveredHeight by mutableIntStateOf(text.coveredEndTop)

    /** Marks the area of the content. */
    val area: Modifier = Modifier.onSizeChanged { size = it }.onPlaced { coordinates = it }

    /** Whether the content has the button in the place of the text. */
    val hasButtons: Boolean get() = buttonCount > 0 && text.isAtEnd

    override val viewportHeight: Dp
        get() = with(density) { state.area.height.toDp() }

    override val coveredTop: Dp
        get() = with(density) { coveredHeight.toDp() }

    override val restingTop: Dp?
        get() = if (text.isEndVisible && !text.isMoving) with(density) { text.endTop.toDp() } else null

    @Composable
    override fun ScreenReaderButtons() {
        DisposableEffect(this) {
            buttonCount++
            onDispose { buttonCount-- }
        }
        if (!text.isAtEnd) return
        val button by button
        Layout(content = { button(Modifier) }) { measurables, _ ->
            val placeables = measurables.map { it.measure(Constraints.fixed(size.width, size.height)) }
            layout(0, 0) {
                // The read of the own coordinates places the button again whenever a part around it scrolls.
                val area = this@StripEndScope.coordinates?.takeIf { it.isAttached }
                val position = coordinates?.let { area?.localPositionOf(it, Offset.Zero) } ?: Offset.Zero
                for (placeable in placeables) placeable.place(-position.round())
            }
        }
    }
}
