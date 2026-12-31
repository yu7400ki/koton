package me.yu7400ki.koton.compose

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.exclude
import androidx.compose.foundation.layout.onConsumedWindowInsetsChanged
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalInspectionMode
import androidx.compose.ui.platform.LocalLayoutDirection
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.FontSpec

/** Lays out the text of the readers, or is null when plain text stands in for the layout. */
internal val LocalTypesetter = staticCompositionLocalOf<Typesetter?> { if (hasOnlySubstitute) null else Layouts.Shared }

/**
 * Lays [document], or only [alone] of it, out for the space that it is given, and lets [state] follow the result.
 *
 * It fills the space. While that is empty, it lays nothing out. [content] shows the state, and receives the part of
 * [contentInsets] that no parent has consumed.
 */
@Composable
internal fun LaidOutText(
    document: Document,
    font: FontSpec,
    state: DocumentReaderState,
    style: ReaderStyle,
    framePolicy: ReaderFramePolicy,
    contentInsets: WindowInsets,
    modifier: Modifier = Modifier,
    alone: Alone? = null,
    content: @Composable (insets: WindowInsets) -> Unit
) {
    // A preview does not even look for the native library.
    val typesetter = if (LocalInspectionMode.current) null else LocalTypesetter.current
    val isSubstituted = typesetter == null
    LaunchedEffect(state, typesetter) { typesetter?.let { state.layOut(it) } }
    LaunchedEffect(state) { state.followText() }
    LaunchedEffect(state) { state.forgetRequests() }
    var consumedInsets by remember { mutableStateOf(WindowInsets(0, 0, 0, 0)) }
    BoxWithConstraints(modifier.onConsumedWindowInsetsChanged { consumedInsets = it }) {
        val insets = remember(contentInsets, consumedInsets) { contentInsets.exclude(consumedInsets) }
        check(constraints.hasBoundedWidth && constraints.hasBoundedHeight) {
            "The reader needs a width and a height. A parent that scrolls gives it none in its direction."
        }
        val density = LocalDensity.current
        val direction = LocalLayoutDirection.current
        val area =
            ReaderArea(
                width = constraints.maxWidth,
                height = constraints.maxHeight,
                insetLeft = insets.getLeft(density, direction),
                insetTop = insets.getTop(density),
                insetRight = insets.getRight(density, direction),
                insetBottom = insets.getBottom(density)
            )
        if (area.width > 0 && area.height > 0) {
            val input =
                remember(document, alone, font, style, framePolicy, area, density, isSubstituted) {
                    ReaderInput(document, font, style, framePolicy, area, density, isSubstituted, alone)
                }
            if (isSubstituted) {
                // A preview can be a picture of the first frame, which has the text only when it is set before the content.
                state.update(input)
            } else {
                SideEffect { state.update(input) }
            }
        }
        content(insets)
    }
}
