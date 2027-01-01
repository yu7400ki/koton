package me.yu7400ki.koton.compose

import android.graphics.Canvas
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.text.selection.LocalTextSelectionColors
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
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
import androidx.compose.ui.semantics.CollectionInfo
import androidx.compose.ui.semantics.CollectionItemInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.ScrollAxisRange
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.collectionInfo
import androidx.compose.ui.semantics.collectionItemInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.focused
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.horizontalScrollAxisRange
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.scrollBy
import androidx.compose.ui.semantics.selected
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
import me.yu7400ki.koton.pager.InternalPagerApi
import me.yu7400ki.koton.pager.LayeredReaderPager
import me.yu7400ki.koton.pager.PageDirection
import me.yu7400ki.koton.pager.PagerLayerScope
import me.yu7400ki.koton.pager.ReaderPageScope
import me.yu7400ki.koton.pager.ReaderPagerLabels
import me.yu7400ki.koton.pager.TapZones
import me.yu7400ki.koton.pager.tap
import me.yu7400ki.koton.pager.turnsAt

/** What a reader shows of a text apart from its characters. */
internal class TextLook(
    val colors: ReaderColors,
    val obscuredEdges: () -> ObscuredEdges = { ObscuredEdges.None },
    val drawBehindText: DrawScope.(VisibleText) -> Unit = {},
    /** How to name what has no words, or null to leave it without a name. */
    val names: ContentNames? = null,
    val image: @Composable ImageScope.() -> Unit,
    val imageHasControls: (Block.Image) -> Boolean = { false },
    /** What the user selects, or null when the text cannot be selected. */
    val selection: SelectionControl? = null,
    /** What the marks of notes do, or null when they are nothing but characters. */
    val notes: NoteControl? = null,
    /** What a tap on a table does, or null when it is like others. */
    val tables: TableTaps? = null,
    /** The columns of a table that scrolls to its sides, or null when all of them are on the screen. */
    val columns: SpokenColumns? = null
) {
    /**
     * Takes a tap at a place that is for the selection, for a mark, or for a table, which takes only those that
     * [isForTables]. Returns false for another tap.
     */
    fun takesTap(point: Offset, isForTables: Boolean = true): Boolean = selection?.takesTap(point) == true ||
        notes?.takesTap(point) == true || (isForTables && tables?.takesTap(point) == true)

    fun painter() = DocumentPainter(colors.text.toArgb(), colors.noteMark.toArgb())
}

/**
 * The pages of [pages], which [state] follows, and [end] after them.
 *
 * Only the characters are in the pages. A screen reader that turns a page goes on in the part that it has scrolled, so
 * what it reads is in one that stays.
 */
@OptIn(InternalPagerApi::class)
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
    val direction = if (pages.isVertical) PageDirection.RightToLeft else PageDirection.LeftToRight
    val tapWidth = state.area.run { insetLeft.toFloat()..(width - insetRight).toFloat() }
    val takesTap = { point: Offset -> look.takesTap(point, isForTables = !tapZones.turnsAt(point.x, tapWidth)) }
    val selects =
        look.selection?.let { control ->
            Modifier.selectsTextByKeys(control).selectsTextByMouse(control) { point ->
                if (!takesTap(point)) pages.pager.tap(point.x, tapWidth, tapZones, direction, onCenterTap)
            }
        }
    LayeredReaderPager(
        state = pages.pager,
        modifier = Modifier.onPlaced { pager = it }.then(selects ?: Modifier),
        direction = direction,
        tapZones = tapZones,
        tapInsets = insets,
        labels = labels,
        onCenterTap = onCenterTap,
        takesTap = takesTap,
        layer = { if (state.substituted == null) PagesParts(state, pages, look, hasEnd = end != null, overlay) },
        end = end?.let { content ->
            {
                EndPage(state, look.obscuredEdges, content) { page ->
                    pages.isEndVisible =
                        page != null && pager?.let { abs(it.localPositionOf(page).x) < it.size.width } == true
                }
            }
        }
    ) { page ->
        val substituted = state.substituted
        if (substituted != null) {
            // Screen readers find what is placed last, so the text is above the buttons.
            ScreenReaderButtons()
            val scrolls = Modifier.scrollsPages(state, pages, hasEnd = end != null)
            SubstituteText(substituted, substituted.conditions.document.blockInBody(state.position), look, scrolls)
            Box(Modifier.fillMaxSize()) { overlay(page) }
        } else {
            pages.rememberTextOn(page)?.let { PageDrawing(it, look) }
        }
    }
}

@Composable
private fun PagedText.rememberTextOn(page: Int): VisibleText? {
    val origin = origin
    return remember(this, page, origin) { textOn(page) }
}

/** What is on the pages of [pages] apart from the characters, with [overlay] over each of them. */
@OptIn(InternalPagerApi::class)
@Composable
private fun PagerLayerScope.PagesParts(
    state: DocumentReaderState,
    pages: PagedText,
    look: TextLook,
    hasEnd: Boolean,
    overlay: @Composable BoxScope.(page: Int) -> Unit
) {
    val current = if (pages.pager.isAtEnd) null else pages.pager.currentPage
    val text = current?.let { pages.rememberTextOn(it) }
    val parts = rememberPageParts(text, look, pages.bounds.takeIf { current != null })
    // A page that comes back has the state that it had.
    val savedImages = rememberSaveableStateHolder()
    val savedOverlays = rememberSaveableStateHolder()
    PartsArea(parts, Modifier.scrollsPages(state, pages, hasEnd)) {
        SpokenParts(parts, look)
        for (page in visiblePages) {
            savedImages.SaveableStateProvider(page) {
                val images = if (page == current) parts.images else pages.rememberTextOn(page)?.images().orEmpty()
                PageImages(images, parts, look, isRead = page == current, Modifier.movesWithPage(page))
            }
        }
    }
    for (page in visiblePages) {
        savedOverlays.SaveableStateProvider(page) {
            Box(Modifier.fillMaxSize().movesWithPage(page)) { overlay(page) }
        }
    }
    val selection = look.selection ?: return
    for (page in visiblePages) {
        if (selection.handles.none { it.page == page }) continue
        key(page) { Box(Modifier.fillMaxSize().movesWithPage(page)) { SelectionHandles(selection, page) } }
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
    val edges = rememberUpdatedState(obscuredEdges)
    return remember(page, state, density) { PageEndScope(page, state, density, edges) }
}

/** The place of an end that is a page. */
private class PageEndScope(
    private val page: ReaderPageScope,
    private val state: DocumentReaderState,
    private val density: Density,
    private val edges: State<() -> ObscuredEdges>
) : EndScope {
    override val viewportHeight: Dp
        get() = with(density) { state.area.height.toDp() }

    override val coveredTop: Dp
        get() = maxOf(edges.value().top.restingHeight, with(density) { state.area.insetTop.toDp() })

    override val restingTop: Dp?
        get() = if (state.isAtEnd && !state.isMoving) 0.dp else null

    @Composable
    override fun ScreenReaderButtons() = page.ScreenReaderButtons()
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

/** The page that has [text], which nothing turns. */
@Composable
internal fun LaidOutPage(text: VisibleText, look: TextLook) {
    PageDrawing(text, look)
    val parts = rememberPageParts(text, look, pageBounds = null)
    PartsArea(parts) {
        SpokenParts(parts, look)
        PageImages(parts.images, parts, look)
    }
}

/** Draws the characters of [text] and what is behind them. */
@Composable
private fun PageDrawing(text: VisibleText, look: TextLook) {
    val painter = remember(look.colors) { look.painter() }
    val highlight = LocalTextSelectionColors.current.backgroundColor
    Spacer(
        Modifier.fillMaxSize().graphicsLayer().drawBehind {
            look.drawBehindText(this, text)
            look.selection?.let { drawSelection(it, text, highlight) }
            drawText(text) { painter.draw(it, text.layout, text.lines) }
        }
    )
}

/** Draws the selected characters of [text] with [color] behind them. */
internal fun DrawScope.drawSelection(control: SelectionControl, text: VisibleText, color: Color) {
    val range = control.selection.range ?: return
    for (rect in text.rects(range)) drawRect(color, rect.topLeft, rect.size)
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

/** The images of a page and what screen readers read of it, in the order of its lines, of which [lastLine] is the last. */
private class PageParts(val reading: Reading, val images: List<ImagePlace>, private val lastLine: Int) {
    /** The area that has them all, which leaves the margins of the page to the buttons. */
    val area: IntRect =
        (reading.parts.map { it.bounds } + images.map { it.bounds }).reduceOrNull(IntRect::union) ?: IntRect.Zero

    /** The parts are read before the overlay and the buttons, which have an order of 0 and more. */
    fun orderOf(line: Int): Float = (line - lastLine - 1).toFloat()

    fun placeOf(bounds: IntRect): Modifier = Modifier.placedAt(bounds.translate(-area.topLeft))
}

/** Returns the parts of [text]. A page without a part to read gets a name in [pageBounds], unless that is null. */
@Composable
private fun rememberPageParts(text: VisibleText?, look: TextLook, pageBounds: IntRect?): PageParts {
    val spoken = rememberSpokenParts(text, look)
    val images = remember(text) { text?.images().orEmpty() }
    val lines = text?.lines ?: 0..0
    return PageParts(readingOf(spoken, images, look, pageBounds, lines.first), images, lines.last)
}

/** The area of [parts], to which [modifier] is applied. */
@Composable
private fun PartsArea(parts: PageParts, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val group =
        Modifier.semantics {
            isTraversalGroup = true
            traversalIndex = -1f
        }
    Box(Modifier.placedAt(parts.area).then(modifier).then(group)) { content() }
}

@Composable
private fun SpokenParts(parts: PageParts, look: TextLook) {
    for (part in parts.reading.parts) {
        // A screen reader that finds the part that it has read on another page would go on after it.
        key(part.key) { SpokenText(part, parts::orderOf, look, parts.placeOf(part.bounds)) }
    }
}

/** The [images] of a page in the area of [parts], which are among them when the page [isRead]. */
@Composable
private fun PageImages(
    images: List<ImagePlace>,
    parts: PageParts,
    look: TextLook,
    isRead: Boolean = true,
    modifier: Modifier = Modifier
) {
    for (placed in images) {
        key(placed.position) {
            val semantics = if (isRead && !placed.isInText) Modifier else Modifier.clearAndSetSemantics {}
            Box(parts.placeOf(placed.bounds).then(modifier).then(semantics), propagateMinConstraints = true) {
                val name = parts.reading.nameOf(placed.image)
                VisibleImage(placed.image, name, look, parts.orderOf(placed.line), Modifier)
            }
        }
    }
}

/** Remembers what screen readers read of the characters of [text]. */
@Composable
internal fun rememberSpokenParts(text: VisibleText?, look: TextLook): List<SpokenPart> {
    val names = look.notes?.names
    return remember(text, names) { text?.spokenParts(names).orEmpty() }
}

/** What screen readers read of [part] and can do with it. [orderOf] returns the place of a line. */
@Composable
internal fun SpokenText(
    part: SpokenPart,
    orderOf: (line: Int) -> Float,
    look: TextLook,
    modifier: Modifier = Modifier
) {
    val order = orderOf(part.firstLine) + part.orderOnLine
    if (part.table != null) return SpokenTable(part, part.table, order, orderOf, look, modifier)
    Spacer(
        modifier.semantics {
            if (part.isName) contentDescription = part.text else text = AnnotatedString(part.text)
            if (part.isHeading) heading()
            traversalIndex = order
            part.cell?.let { cell ->
                collectionItemInfo =
                    CollectionItemInfo(rowIndex = cell.row, rowSpan = 1, columnIndex = cell.column, columnSpan = 1)
                look.tables?.let { tables ->
                    onClick {
                        part.range?.let { tables.onTap(it.start) }
                        true
                    }
                }
            }
            val actions = look.notes?.actionsOf(part).orEmpty() + look.selection?.actionsOf(part).orEmpty()
            if (actions.isNotEmpty()) customActions = actions
            if (look.selection?.isSelected(part) == true) selected = true
            // The change of the focus leads a screen reader here.
            if (look.notes?.leadsTo(part) == true) focused = true
        }
    )
}

/** The cells of [table] in the area of [part], which has the place [order]. */
@Composable
private fun SpokenTable(
    part: SpokenPart,
    table: Block.Table,
    order: Float,
    orderOf: (line: Int) -> Float,
    look: TextLook,
    modifier: Modifier
) {
    val group =
        Modifier.semantics {
            isTraversalGroup = true
            traversalIndex = order
            collectionInfo = CollectionInfo(rowCount = table.rowCount, columnCount = table.columnCount)
        }
    Box(modifier.then(group)) {
        for (cell in part.cells) {
            key(cell.key) {
                val place =
                    look.columns?.placeOf(cell, table, origin = part.bounds.topLeft)
                        ?: Modifier.placedAt(cell.bounds.translate(-part.bounds.topLeft))
                SpokenText(cell, orderOf, look, place)
            }
        }
    }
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
            look.image(ImageContent(image))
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
