package me.yu7400ki.koton.compose

import android.graphics.Insets
import android.graphics.Rect
import android.view.View
import android.view.ViewTreeObserver.OnGlobalLayoutListener
import android.view.WindowInsets.Type
import androidx.annotation.StringRes
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.inset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.FontSpec
import me.yu7400ki.koton.KotonException

/** The default values of a reader. */
public object ReaderDefaults {
    /**
     * The system bars, with the size that they have while they are shown, and the display cutout.
     *
     * They are those of the window. For a reader below a bar of the app at the top of the window, use
     * `ReaderDefaults.contentInsets.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom)`.
     */
    public val contentInsets: WindowInsets
        @Composable get() {
            val view = LocalView.current
            val covered = remember(view) { mutableStateOf(view.coveredEdges()) }
            // The system changes the insets and the place of the view only together with a layout.
            DisposableEffect(view) {
                val listener = OnGlobalLayoutListener { covered.value = view.coveredEdges() }
                view.viewTreeObserver.addOnGlobalLayoutListener(listener)
                onDispose { view.viewTreeObserver.removeOnGlobalLayoutListener(listener) }
            }
            return with(covered.value) { WindowInsets(left, top, right, bottom) }
        }

    /** Dark text on a light page, or light text on a dark page in the dark theme of the device. */
    @Composable
    public fun colors(): ReaderColors = if (isSystemInDarkTheme()) DarkColors else LightColors

    /** A turning ring in the color of the text. Screen readers announce that the text is loading. */
    @Composable
    public fun Loading(colors: ReaderColors, modifier: Modifier = Modifier) {
        val label = stringResource(R.string.koton_compose_loading)
        val turn by rememberInfiniteTransition().animateFloat(
            0f,
            360f,
            infiniteRepeatable(tween(1_000, easing = LinearEasing))
        )
        Box(modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Spacer(
                Modifier
                    .size(40.dp)
                    .semantics {
                        contentDescription = label
                        liveRegion = LiveRegionMode.Polite
                    }.drawBehind {
                        val stroke = Stroke(4.dp.toPx(), cap = StrokeCap.Round)
                        inset(stroke.width / 2) { drawArc(colors.text, turn, 270f, useCenter = false, style = stroke) }
                    }
            )
        }
    }

    /** A frame with the description of [image], in the place of the picture. */
    @Composable
    public fun Image(image: Block.Image, colors: ReaderColors, modifier: Modifier = Modifier) {
        Box(modifier.fillMaxSize().border(1.dp, colors.text).padding(8.dp), contentAlignment = Alignment.Center) {
            image.description?.let {
                BasicText(it, style = textStyle(colors), overflow = TextOverflow.Ellipsis)
            }
        }
    }

    /**
     * A panel over the text with [DocumentNote] and a button that calls [close], in a window of its own.
     *
     * The back gesture and a tap beside the panel call it as well. [modifier] is applied to the panel. [onNoteMarkTap]
     * is called with the index of the other note for a tap on its mark. With null, the default, nothing follows such a
     * tap.
     */
    @Composable
    public fun Note(
        document: Document,
        note: Int,
        font: FontSpec,
        close: () -> Unit,
        modifier: Modifier = Modifier,
        selection: ReaderSelection? = null,
        style: ReaderStyle = ReaderStyle.Default,
        colors: ReaderColors = ReaderDefaults.colors(),
        labels: ReaderLabels = ReaderLabels.Default,
        onNoteMarkTap: ((note: Int) -> Unit)? = null,
        image: @Composable ImageScope.() -> Unit = { ReaderDefaults.Image(this.image, colors) },
        selectionMenu: @Composable (SelectedText) -> Unit = { ReaderDefaults.SelectionMenu(it) }
    ) {
        val currentClose by rememberUpdatedState(close)
        // Android can go on to show a window that changes its size just after its first frame cut at the first size.
        Dialog(onDismissRequest = close, properties = DialogProperties(usePlatformDefaultWidth = false)) {
            Box(
                modifier =
                    Modifier
                        .fillMaxSize()
                        .pointerInput(Unit) { detectTapGestures { currentClose() } }
                        .safeDrawingPadding()
                        .padding(24.dp),
                contentAlignment = Alignment.Center
            ) {
                Column(
                    modifier =
                        modifier
                            .widthIn(max = 560.dp)
                            .pointerInput(Unit) { detectTapGestures {} }
                            .background(colors.background, RoundedCornerShape(16.dp))
                            .padding(start = 24.dp, top = 16.dp, end = 24.dp, bottom = 16.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                    horizontalAlignment = Alignment.End
                ) {
                    DocumentNote(
                        document,
                        note,
                        font,
                        Modifier.weight(1f, fill = false),
                        selection,
                        style,
                        colors,
                        labels,
                        onNoteMarkTap,
                        image,
                        selectionMenu
                    )
                    LabelButton(stringResource(R.string.koton_compose_close_note), colors, close)
                }
            }
        }
    }

    /**
     * The menu of the device for selected text, beside [SelectedText.bounds]. It has the actions to copy the text and to
     * select all of it, [items] between the two, and the actions of other apps that process text.
     *
     * The device shows no such menu in a `Popup`. Put the text in a `Dialog`, or use another menu there.
     */
    @Composable
    public fun SelectionMenu(selected: SelectedText, items: List<SelectionMenuItem> = emptyList()) {
        FloatingSelectionMenu(selected, items)
    }

    /** A message for the reason of [error] and a button that calls [retry]. */
    @Composable
    public fun Failure(error: KotonException, retry: () -> Unit, colors: ReaderColors, modifier: Modifier = Modifier) {
        Box(modifier.fillMaxSize().verticalScroll(rememberScrollState()), contentAlignment = Alignment.Center) {
            Column(
                modifier = Modifier.padding(24.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                BasicText(
                    text = stringResource(error.reason.message),
                    modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                    style = textStyle(colors)
                )
                LabelButton(stringResource(R.string.koton_compose_retry), colors, retry)
            }
        }
    }
}

@Composable
private fun LabelButton(label: String, colors: ReaderColors, onClick: () -> Unit) {
    val shape = RoundedCornerShape(percent = 50)
    Box(
        modifier =
            Modifier
                .clip(shape)
                .border(1.dp, colors.text, shape)
                .clickable(role = Role.Button, onClick = onClick)
                .heightIn(min = 48.dp)
                .padding(horizontal = 24.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center
    ) {
        BasicText(label, style = textStyle(colors))
    }
}

private val LightColors = ReaderColors(text = Color(0xFF1C1B1F), background = Color.White)

private val DarkColors = ReaderColors(text = Color(0xFFE6E1E5), background = Color(0xFF121212))

private fun textStyle(colors: ReaderColors) =
    TextStyle(color = colors.text, fontSize = 16.sp, lineHeight = 24.sp, textAlign = TextAlign.Center)

private val KotonException.Reason.message: Int
    @StringRes get() = when (this) {
        KotonException.Reason.FontNotFound -> R.string.koton_compose_font_not_found
        KotonException.Reason.FontUnreadable -> R.string.koton_compose_font_unreadable
        KotonException.Reason.FontUnsupported -> R.string.koton_compose_font_unsupported
        KotonException.Reason.InvalidOption -> R.string.koton_compose_invalid_option
        KotonException.Reason.InvalidDocument -> R.string.koton_compose_invalid_document
        KotonException.Reason.UnknownFontName -> R.string.koton_compose_unknown_font_name
        KotonException.Reason.TooLarge -> R.string.koton_compose_too_large
        KotonException.Reason.NativeLibraryMissing -> R.string.koton_compose_native_library_missing
        KotonException.Reason.Internal -> R.string.koton_compose_internal
    }

/** Returns the widths at the edges of this view that the system bars cover while they are shown, or the cutout. */
private fun View.coveredEdges(): Insets {
    val insets =
        rootWindowInsets?.getInsetsIgnoringVisibility(Type.systemBars() or Type.displayCutout()) ?: return Insets.NONE
    // Before the first layout, the view counts as one that fills its window.
    if (!isLaidOut) return insets
    return insets.within(boundsInRoot(), rootView.width, rootView.height)
}

/** Returns the bounds in the root view, which a window that moves up for the keyboard does not change. */
internal fun View.boundsInRoot(): Rect {
    val (rootLeft, rootTop) = IntArray(2).also(rootView::getLocationInWindow)
    val (left, top) = IntArray(2).also(::getLocationInWindow)
    return Rect(0, 0, width, height).apply { offset(left - rootLeft, top - rootTop) }
}

/** Returns the parts of these insets of a window that are in [bounds]. */
internal fun Insets.within(bounds: Rect, windowWidth: Int, windowHeight: Int): Insets = Insets.of(
    (left - bounds.left).coerceAtLeast(0),
    (top - bounds.top).coerceAtLeast(0),
    (right - (windowWidth - bounds.right)).coerceAtLeast(0),
    (bottom - (windowHeight - bounds.bottom)).coerceAtLeast(0)
)
