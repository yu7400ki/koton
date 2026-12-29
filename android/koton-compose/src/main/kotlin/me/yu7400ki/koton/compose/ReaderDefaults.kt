package me.yu7400ki.koton.compose

import android.graphics.Insets
import android.graphics.Rect
import android.view.View
import android.view.ViewTreeObserver.OnGlobalLayoutListener
import android.view.WindowInsets.Type
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalView

/** The default values of a reader. */
public object ReaderDefaults {
    /** The system bars, with the size that they have while they are shown, and the display cutout. */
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
}

/** Returns the widths at the edges of this view that the system bars cover while they are shown, or the cutout. */
private fun View.coveredEdges(): Insets {
    val insets =
        rootWindowInsets?.getInsetsIgnoringVisibility(Type.systemBars() or Type.displayCutout()) ?: return Insets.NONE
    // Before the first layout, the view counts as one that fills its window.
    if (!isLaidOut) return insets
    val (left, top) = IntArray(2).also(::getLocationInWindow)
    return insets.within(Rect(left, top, left + width, top + height), rootView.width, rootView.height)
}

/** Returns the parts of these insets of a window that are in [bounds]. */
internal fun Insets.within(bounds: Rect, windowWidth: Int, windowHeight: Int): Insets = Insets.of(
    (left - bounds.left).coerceAtLeast(0),
    (top - bounds.top).coerceAtLeast(0),
    (right - (windowWidth - bounds.right)).coerceAtLeast(0),
    (bottom - (windowHeight - bounds.bottom)).coerceAtLeast(0)
)
