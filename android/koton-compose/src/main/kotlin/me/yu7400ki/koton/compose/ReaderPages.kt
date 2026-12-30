package me.yu7400ki.koton.compose

import android.graphics.Canvas
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.ScrollAxisRange
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.horizontalScrollAxisRange
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.scrollBy
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.text
import androidx.compose.ui.semantics.traversalIndex
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlinx.coroutines.launch
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.DocumentPainter
import me.yu7400ki.koton.WritingMode
import me.yu7400ki.koton.pager.PageDirection
import me.yu7400ki.koton.pager.ReaderPageScope
import me.yu7400ki.koton.pager.ReaderPager
import me.yu7400ki.koton.pager.ReaderPagerLabels
import me.yu7400ki.koton.pager.TapZones

/** What a reader shows of a text apart from its characters. */
internal class TextLook(
    val colors: ReaderColors,
    val obscuredEdges: () -> ObscuredEdges = { ObscuredEdges.None },
    val drawBehindText: DrawScope.(VisibleText) -> Unit = {},
    /** How to name what has no words, or null to leave it without a name. */
    val names: ContentNames? = null,
    val image: @Composable (Block.Image) -> Unit,
    val imageHasControls: (Block.Image) -> Boolean = { false }
)

/** The pages of [pages], which [state] follows, and [end] after them. */
@Composable
internal fun ReaderPages(
    state: DocumentReaderState,
    pages: PagedText,
    look: TextLook,
    insets: WindowInsets,
    tapZones: TapZones,
    labels: ReaderPagerLabels,
    onCenterTap: (() -> Unit)?,
    overlay: @Composable BoxScope.(page: Int) -> Unit,
    end: (@Composable EndScope.() -> Unit)?
) {
    var pager: LayoutCoordinates? by remember { mutableStateOf(null) }
    ReaderPager(
        state = pages.pager,
        modifier = Modifier.onPlaced { pager = it },
        direction = if (pages.isVertical) PageDirection.RightToLeft else PageDirection.LeftToRight,
        tapZones = tapZones,
        tapInsets = insets,
        labels = labels,
        onCenterTap = onCenterTap,
        end = end?.let { content ->
            {
                EndPage(state, look.obscuredEdges, content) { page ->
                    pages.isEndVisible =
                        page != null && pager?.let { abs(it.localPositionOf(page).x) < it.size.width } == true
                }
            }
        }
    ) { page ->
        val scrolls = Modifier.scrollsPages(state, pages, hasEnd = end != null)
        val substituted = state.substituted
        val origin = pages.origin
        val text = remember(pages, page, origin) { pages.textOn(page) }
        Box(Modifier.fillMaxSize()) {
            // Screen readers find what is placed last, so the text is above the buttons.
            ScreenReaderButtons()
            when {
                substituted != null -> SubstituteText(substituted, state.position.block, look, scrolls)
                text != null -> LaidOutPage(text, look, scrolls, pages.bounds)
                else -> PageParts(null, look, scrolls, pages.bounds)
            }
            overlay(page)
        }
    }
}

/**
 * Lets the [text] inside take the focus when it appears for the first time. When another one follows, that takes it
 * only if the one before had it, and leaves it to another part of the app otherwise.
 */
@Composable
internal fun Modifier.takesFocusOnceFor(text: MovableText): Modifier {
    val focus = remember { ReaderFocus() }
    val entry = remember(text) { FocusEntry(isWithheld = !focus.isTaken) }
    // The text asks for the focus in the frame in which they appear.
    LaunchedEffect(entry) {
        withFrameNanos {}
        entry.isWithheld = false
    }
    return onFocusChanged { focus.isTaken = it.hasFocus }
        .focusProperties { onEnter = { if (entry.isWithheld) cancelFocusChange() } }
        .focusGroup()
}

/** Whether the text has the focus. The one that appears first may take it like one that follows a text with it. */
private class ReaderFocus {
    var isTaken = true
}

/** Whether a text may not take the focus now. */
private class FocusEntry(var isWithheld: Boolean)

/** The page that has [content]. [onMoved] receives its place whenever that changes, and null when it is gone. */
@Composable
private fun ReaderPageScope.EndPage(
    state: DocumentReaderState,
    obscuredEdges: () -> ObscuredEdges,
    content: @Composable EndScope.() -> Unit,
    onMoved: (LayoutCoordinates?) -> Unit
) {
    DisposableEffect(Unit) { onDispose { onMoved(null) } }
    val scope = rememberPageEndScope(this, state, obscuredEdges)
    Box(Modifier.fillMaxSize().onGloballyPositioned { onMoved(it) }) { scope.content() }
}

@Composable
private fun rememberPageEndScope(
    page: ReaderPageScope,
    state: DocumentReaderState,
    obscuredEdges: () -> ObscuredEdges
): EndScope {
    val density = LocalDensity.current
    val edges by rememberUpdatedState(obscuredEdges)
    val scope = remember(page, state, density) {
        PageEndScope(page, state, density, Snapshot.withoutReadObservation { edges().top })
    }
    LaunchedEffect(scope) { snapshotFlow { edges() }.collect { if (it.isSettled) scope.obscuredTop = it.top } }
    return scope
}

/** The place of an end that is a page. [obscuredTop] is the height that is covered at the top when nothing moves. */
private class PageEndScope(
    page: ReaderPageScope,
    private val state: DocumentReaderState,
    private val density: Density,
    obscuredTop: Dp
) : EndScope,
    ReaderPageScope by page {
    var obscuredTop by mutableStateOf(obscuredTop)

    override val viewportHeight: Dp
        get() = with(density) { state.area.height.toDp() }

    override val coveredTop: Dp
        get() = maxOf(obscuredTop, with(density) { state.area.insetTop.toDp() })

    override val restingTop: Dp?
        get() = if (state.isAtEnd && !state.isMoving) 0.dp else null
}

/**
 * Offers the turns of [pages] as the scroll actions of the text. A screen reader that reaches an end of the text turns
 * the page with them and goes on.
 */
@Composable
private fun Modifier.scrollsPages(state: DocumentReaderState, pages: PagedText, hasEnd: Boolean): Modifier {
    val scope = rememberCoroutineScope()
    val pager = pages.pager
    return semantics {
        val last = pager.pageCount - (if (hasEnd) 0 else 1)
        val place = { pager.currentPage + (if (pager.isAtEnd) 1 else 0) }
        horizontalScrollAxisRange = ScrollAxisRange(value = { place().toFloat() }, maxValue = { last.toFloat() })
        // The distance only tells the direction. It is 0 for a part that is on the screen already.
        scrollBy { distance, _ ->
            val canTurn = if (distance > 0) place() < last else distance < 0 && place() > 0
            if (canTurn) scope.launch { if (distance > 0) state.moveForward() else state.moveBackward() }
            canTurn
        }
    }
}

/** Draws [text], and has the parts of [PageParts]. */
@Composable
internal fun LaidOutPage(
    text: VisibleText,
    look: TextLook,
    modifier: Modifier = Modifier,
    pageBounds: IntRect? = null
) {
    PageDrawing(text, look)
    PageParts(text, look, modifier, pageBounds)
}

/** Draws the characters of [text] and what is behind them. */
@Composable
private fun PageDrawing(text: VisibleText, look: TextLook) {
    val painter = remember(look.colors) { DocumentPainter(look.colors.text.toArgb()) }
    val settling by rememberSettling { look.obscuredEdges().isSettled }
    Spacer(
        Modifier.fillMaxSize().graphicsLayer().drawBehind {
            look.drawBehindText(this, text)
            // Only vertical lines have characters that start above the edge and end below it.
            val isVertical = text.layout.frame.writingMode == WritingMode.VerticalRl
            val cover = look.obscuredEdges().top.toPx()
            drawText(text) {
                if (isVertical && cover > 0f && settling > 0f) {
                    val edge = cover - text.origin.y
                    painter.draw(it, text.layout, text.lines, fadeBefore = edge, fadeAlpha = 1 - settling)
                } else {
                    // The painter measures the characters only for a place before which they fade.
                    painter.draw(it, text.layout, text.lines)
                }
            }
        }
    )
}

/** Calls [draw] with the canvas moved to the origin of [text]. */
internal inline fun DrawScope.drawText(text: VisibleText, draw: (Canvas) -> Unit) {
    drawIntoCanvas {
        val canvas = it.nativeCanvas
        canvas.save()
        canvas.translate(text.origin.x, text.origin.y)
        draw(canvas)
        canvas.restore()
    }
}

/**
 * The images of [text] and what screen readers read of the page, in the order of the text. A page without a part to read
 * gets a name in [pageBounds], unless that is null. [modifier] is applied to the area that has them all, which leaves the
 * margins of the page to the buttons.
 */
@Composable
private fun PageParts(text: VisibleText?, look: TextLook, modifier: Modifier, pageBounds: IntRect?) {
    val spoken = remember(text) { text?.spokenParts().orEmpty() }
    val images = remember(text) { text?.images().orEmpty() }
    val lines = text?.lines ?: 0..0
    val reading = readingOf(spoken, images, look, pageBounds, lines.first)
    val area = (reading.parts.map { it.bounds } + images.map { it.bounds }).reduceOrNull(IntRect::union) ?: return
    // The parts are read before the overlay and the buttons, which have an order of 0 and more.
    val order = { line: Int -> (line - lines.last - 1).toFloat() }
    Box(
        Modifier.placedAt(area).then(modifier).semantics {
            isTraversalGroup = true
            traversalIndex = -1f
        }
    ) {
        for (part in reading.parts) {
            SpokenText(part, order(part.firstLine), Modifier.placedAt(part.bounds.translate(-area.topLeft)))
        }
        for (placed in images) {
            val place = Modifier.placedAt(placed.bounds.translate(-area.topLeft))
            VisibleImage(placed.image, reading.nameOf(placed.image), look, order(placed.line), place)
        }
    }
}

/** What screen readers read of [part] at the place [order]. */
@Composable
internal fun SpokenText(part: SpokenPart, order: Float, modifier: Modifier = Modifier) {
    Spacer(
        modifier.semantics {
            if (part.isName) contentDescription = part.text else text = AnnotatedString(part.text)
            traversalIndex = order
        }
    )
}

/**
 * Shows [image] and gives screen readers its [name] at the place [order]. The parts of the image follow, but only when
 * it has controls or no description.
 */
@Composable
internal fun VisibleImage(image: Block.Image, name: String?, look: TextLook, order: Float, modifier: Modifier) {
    val hidesParts = image.description != null && !look.imageHasControls(image)
    val group =
        Modifier.semantics {
            isTraversalGroup = true
            traversalIndex = order
        }
    Box(modifier.then(group), propagateMinConstraints = true) {
        if (name != null) {
            // The name is beside the parts and below them. Around them, it would have no place in the order.
            Spacer(
                Modifier.semantics {
                    contentDescription = name
                    role = Role.Image
                    traversalIndex = -1f
                }
            )
        }
        Box(if (hidesParts) Modifier.clearAndSetSemantics {} else Modifier, propagateMinConstraints = true) {
            look.image(image)
        }
    }
}

internal fun IntRect.union(other: IntRect) =
    IntRect(minOf(left, other.left), minOf(top, other.top), maxOf(right, other.right), maxOf(bottom, other.bottom))

internal fun IntRect.toConstraints(): Constraints = Constraints.fixed(width.coerceAtLeast(0), height.coerceAtLeast(0))

/** Gives a part of a reader the place and the size of [bounds]. */
internal fun Modifier.placedAt(bounds: IntRect): Modifier = layout { measurable, constraints ->
    val placeable = measurable.measure(bounds.toConstraints())
    layout(constraints.maxWidth, constraints.maxHeight) { placeable.place(bounds.topLeft) }
}
