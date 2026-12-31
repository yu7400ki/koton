package me.yu7400ki.koton.pager

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.round

/**
 * What the content of a page of a [ReaderPager] can place.
 *
 * Only the libraries of koton implement it. It can get more members in a later version, which breaks other
 * implementations.
 */
@Stable
public interface ReaderPageScope {
    /**
     * Places the buttons that screen readers offer for the tap zones. They cover the zones of the screen wherever the
     * call is, take no space, and let pointers through.
     *
     * Call it once in content that scrolls, inside of the part that scrolls, and in a page with a part that takes taps or
     * has a description to read. The call comes before those parts:
     *
     * ```
     * Box(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
     *     ScreenReaderButtons()
     *     NextChapterButton()
     * }
     * ```
     *
     * Leave space beside the parts in every zone, because parts that cover a zone hide its button from screen readers. A
     * part around the call has no description of its own, which screen readers would skip.
     *
     * The part that scrolls is one that keeps all of its content composed, like `verticalScroll`. Show a long list
     * outside of the pager, such as in a sheet that a part of the content opens.
     *
     * Screen readers read the content first, and then the buttons. Without a call, the buttons lie over a page and
     * below the content after the last page.
     */
    @Composable
    public fun ScreenReaderButtons()
}

/**
 * The scope of one page. The page places [buttons], which show nothing unless the page [isCurrent]. While it does,
 * [placed] contains this scope.
 */
internal class PageScope(
    val isCurrent: () -> Boolean,
    private val buttons: State<@Composable () -> Unit>,
    private val placed: MutableList<PageScope>
) : ReaderPageScope {
    private var size by mutableStateOf(IntSize.Zero)
    private var page: LayoutCoordinates? = null

    /** Marks the area of the page, which the buttons cover. */
    val area: Modifier =
        Modifier
            .layout { measurable, constraints ->
                size = IntSize(constraints.maxWidth, constraints.maxHeight)
                val placeable = measurable.measure(constraints)
                layout(placeable.width, placeable.height) { placeable.place(IntOffset.Zero) }
            }.onPlaced { page = it }

    @Composable
    override fun ScreenReaderButtons() {
        DisposableEffect(this) {
            placed += this@PageScope
            onDispose { placed -= this@PageScope }
        }
        if (!isCurrent()) return
        Layout(content = buttons.value) { measurables, _ ->
            val placeables = measurables.map { it.measure(Constraints.fixed(size.width, size.height)) }
            layout(0, 0) {
                // The read of the own coordinates places the buttons again whenever a part around them scrolls.
                val page = page?.takeIf { it.isAttached }
                val position = coordinates?.let { page?.localPositionOf(it, Offset.Zero) } ?: Offset.Zero
                for (placeable in placeables) placeable.place(-position.round())
            }
        }
    }
}
