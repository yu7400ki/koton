package me.yu7400ki.koton.aozora.reader

import android.view.Window
import android.view.WindowInsets.Type
import android.view.WindowInsetsController
import android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
import android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
import android.view.WindowManager
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Surface
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.DialogWindowProvider
import me.yu7400ki.koton.aozora.R
import me.yu7400ki.koton.aozora.ui.Heading

/**
 * A sheet that leaves some of the screen in its own color. It comes from the lower edge, or from the right one when it
 * would cover most of a low screen.
 *
 * @param hasHeading whether the sheet shows its [name] at the lower edge too. It always does at the right one.
 * @param hidesStatusBar whether the status bar stays hidden, as it is while the text is read.
 */
@Composable
internal fun ReaderSheet(
    name: String,
    hasHeading: Boolean,
    hidesStatusBar: Boolean,
    onClose: () -> Unit,
    content: @Composable ColumnScope.() -> Unit
) {
    if (opensAtSide()) {
        SideSheet(name, hidesStatusBar, onClose, content)
        return
    }
    val window = LocalWindowInfo.current.containerDpSize.height
    ModalBottomSheet(
        onDismissRequest = onClose,
        modifier = Modifier.semantics { paneTitle = name },
        sheetState =
            rememberBottomSheetState(SheetValue.Hidden, enabledValues = setOf(SheetValue.Hidden, SheetValue.Expanded)),
        scrimColor = Color.Transparent
    ) {
        if (hidesStatusBar) DialogWindow { it.hideStatusBar() }
        Column(Modifier.heightIn(max = maxOf(window - 240.dp, window * 0.6f))) {
            if (hasHeading) Heading(name, Modifier.padding(16.dp, 0.dp, 16.dp, 8.dp))
            content()
        }
    }
}

/** Whether a sheet at the lower edge would cover most of the text, and the screen has room for one beside it. */
@Composable
private fun opensAtSide(): Boolean {
    val window = LocalWindowInfo.current.containerDpSize
    if (window.height < 480.dp) return window.width >= 560.dp
    return window.width > window.height && window.width >= 840.dp
}

/** A sheet from the right edge. The back gesture, a tap beside it, and its button slide it out before [onClose]. */
@Composable
private fun SideSheet(
    name: String,
    hidesStatusBar: Boolean,
    onClose: () -> Unit,
    content: @Composable ColumnScope.() -> Unit
) {
    val visible = remember { MutableTransitionState(false).apply { targetState = true } }
    val close = { visible.targetState = false }
    val currentOnClose by rememberUpdatedState(onClose)
    LaunchedEffect(visible.isIdle, visible.currentState) {
        if (visible.isIdle && !visible.currentState) currentOnClose()
    }
    Dialog(close, DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        val color = MaterialTheme.colorScheme.surfaceContainerLow
        DialogWindow {
            it.showScreenBehind(hasLightBars = color.luminance() > 0.5f)
            if (hidesStatusBar) it.hideStatusBar()
        }
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.CenterEnd) {
            Spacer(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { close() } })
            val motion = MaterialTheme.motionScheme
            AnimatedVisibility(
                visibleState = visible,
                enter = slideInHorizontally(motion.defaultSpatialSpec()) { it },
                exit = slideOutHorizontally(motion.fastSpatialSpec()) { it }
            ) {
                Surface(
                    Modifier.fillMaxHeight().semantics {
                        paneTitle = name
                        isTraversalGroup = true
                    },
                    shape = RoundedCornerShape(topStart = 28.dp, bottomStart = 28.dp),
                    color = color,
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)
                ) {
                    val insets = WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.End)
                    Column(Modifier.windowInsetsPadding(insets).width(360.dp)) {
                        Row(
                            Modifier.padding(start = 16.dp, end = 4.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Heading(name, Modifier.weight(1f))
                            IconButton(close) {
                                Icon(painterResource(R.drawable.icon_close), contentDescription = "シートを閉じる")
                            }
                        }
                        content()
                    }
                }
            }
        }
    }
}

/** Calls [change] with the window of the dialog that this is in. */
@Composable
private fun DialogWindow(change: (Window) -> Unit) {
    val window = (LocalView.current.parent as? DialogWindowProvider)?.window ?: return
    SideEffect { change(window) }
}

private fun Window.hideStatusBar() {
    insetsController?.run {
        systemBarsBehavior = WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        hide(Type.statusBars())
    }
}

/** Leaves the screen behind the dialog as it is, up to all edges. */
private fun Window.showScreenBehind(hasLightBars: Boolean) {
    clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND)
    setWindowAnimations(0)
    isNavigationBarContrastEnforced = false
    attributes =
        attributes.apply {
            layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
        }
    val lightBars = APPEARANCE_LIGHT_STATUS_BARS or APPEARANCE_LIGHT_NAVIGATION_BARS
    insetsController?.setSystemBarsAppearance(if (hasLightBars) lightBars else 0, lightBars)
}
