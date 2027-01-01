package me.yu7400ki.koton.aozora.reader

import androidx.annotation.DrawableRes
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterExitState
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.animateFloat
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.SliderState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.traversalIndex
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import me.yu7400ki.koton.aozora.R
import me.yu7400ki.koton.aozora.library.WorkInfo
import me.yu7400ki.koton.compose.ReaderDefaults
import me.yu7400ki.koton.compose.ReadingProgress

/** A bar that slides in from the upper or the lower edge of the screen, also while it still slides out. */
@Composable
private fun BoxScope.SlidingBar(isShown: Boolean, isAtTop: Boolean, content: @Composable () -> Unit) {
    val motion = MaterialTheme.motionScheme
    AnimatedVisibility(
        isShown,
        // Screen readers read the bar at the top before the text, and the other one after it.
        Modifier.align(if (isAtTop) Alignment.TopCenter else Alignment.BottomCenter).semantics {
            isTraversalGroup = true
            traversalIndex = if (isAtTop) -1f else 1f
        },
        // The slides of EnterTransition use another spring when they interrupt the exit.
        enter = EnterTransition.None,
        exit = ExitTransition.None
    ) {
        val steps =
            transition.animateFloat({ motion.fastSpatialSpec() }) { state ->
                if (state == EnterExitState.Visible) SLIDE_STEPS else 0f
            }
        Box(
            Modifier.graphicsLayer {
                val hidden = size.height * (1 - steps.value / SLIDE_STEPS)
                translationY = if (isAtTop) -hidden else hidden
            }
        ) { content() }
    }
}

/** The length of a slide. An animation ends within a hundredth of a step, which is less than a pixel here. */
private const val SLIDE_STEPS = 10f

/**
 * The bar with the title of [work], and with the button for a bookmark while [hasBookmark] is not null, which tells
 * whether there is one on the screen.
 */
@Composable
internal fun BoxScope.ReaderTopBar(
    isShown: Boolean,
    work: WorkInfo?,
    hasBookmark: Boolean?,
    onToggleBookmark: () -> Unit,
    onBack: () -> Unit,
    onHeight: (Int) -> Unit
) {
    SlidingBar(isShown, isAtTop = true) {
        Surface(Modifier.onSizeChanged { onHeight(it.height) }, color = MaterialTheme.colorScheme.surfaceContainer) {
            Row(
                Modifier
                    .fillMaxWidth()
                    .windowInsetsPadding(
                        ReaderDefaults.contentInsets.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal)
                    ).heightIn(min = 64.dp)
                    .padding(horizontal = 4.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                IconButton(onClick = onBack) { Icon(painterResource(R.drawable.icon_back), contentDescription = "戻る") }
                Column(
                    // Screen readers read the author before the button beside both lines.
                    Modifier
                        .weight(1f)
                        .padding(horizontal = 4.dp, vertical = 8.dp)
                        .semantics { isTraversalGroup = true }
                ) {
                    if (work != null) WorkName(work)
                }
                if (hasBookmark != null) {
                    IconButton(onClick = onToggleBookmark) {
                        Icon(
                            painterResource(if (hasBookmark) R.drawable.icon_bookmarked else R.drawable.icon_bookmark),
                            contentDescription = if (hasBookmark) "しおりを外す" else "しおりを挟む"
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun WorkName(work: WorkInfo) {
    Text(
        listOf(work.title, work.subtitle).filter { it.isNotEmpty() }.joinToString("\u3000"),
        Modifier.semantics { heading() },
        overflow = TextOverflow.Ellipsis,
        maxLines = 2,
        style = MaterialTheme.typography.titleMediumEmphasized
    )
    if (work.authors.isEmpty()) return
    Text(
        work.authors,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        overflow = TextOverflow.Ellipsis,
        maxLines = 1,
        style = MaterialTheme.typography.bodySmall
    )
}

/** An operation of the reader below the slider. */
internal class ReaderAction(val label: String, @param:DrawableRes val icon: Int, val onClick: () -> Unit)

/** The panel with the slider through the text and the [actions]. [page] is the color of the text behind its corners. */
@Composable
internal fun BoxScope.ReaderPanel(
    isShown: Boolean,
    progress: ReadingProgress?,
    isScrolled: Boolean,
    isVertical: Boolean,
    readPartAt: (stop: Int) -> String,
    page: Color,
    actions: List<ReaderAction>,
    onSeek: (stop: Int) -> Unit,
    onHeight: (Int) -> Unit
) {
    val insets = ReaderDefaults.contentInsets.only(WindowInsetsSides.Bottom + WindowInsetsSides.Horizontal)
    SlidingBar(isShown, isAtTop = false) {
        Surface(
            Modifier.onSizeChanged { onHeight(it.height) }.background(page),
            shape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp),
            color = MaterialTheme.colorScheme.surfaceContainer
        ) {
            Column(
                Modifier.windowInsetsPadding(insets).padding(16.dp, 12.dp, 16.dp, 8.dp),
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                if (progress != null) PageSlider(progress, isScrolled, isVertical, readPartAt, onSeek)
                FlowRow(Modifier.fillMaxWidth()) {
                    for (action in actions) ActionButton(action, Modifier.weight(shareOf(action.label)))
                }
            }
        }
    }
}

@Composable
private fun ActionButton(action: ReaderAction, modifier: Modifier) {
    Column(
        modifier
            .clip(RoundedCornerShape(16.dp))
            .clickable(role = Role.Button, onClick = action.onClick)
            .heightIn(min = 56.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Icon(painterResource(action.icon), contentDescription = null, modifier = Modifier.size(24.dp))
        Text(
            action.label,
            // A button that is narrower than its label goes to the next row.
            Modifier.width(IntrinsicSize.Max),
            maxLines = 1,
            textAlign = TextAlign.Center,
            style = MaterialTheme.typography.labelMedium
        )
    }
}

/** Moves to a stop of [progress] when the finger leaves the slider. Until then, only the label changes. */
@Composable
private fun PageSlider(
    progress: ReadingProgress,
    isScrolled: Boolean,
    isVertical: Boolean,
    readPartAt: (stop: Int) -> String,
    onSeek: (stop: Int) -> Unit
) {
    val last = progress.stopCount - 1
    // The thumb stays at its place until the reader has moved.
    val slider =
        remember(progress.stop, progress.stopCount) {
            SliderState(progress.stop.toFloat(), (last - 1).coerceAtLeast(0), trackRange = 0f..maxOf(last, 1).toFloat())
        }
    var isMoving by remember { mutableStateOf(false) }
    val stop = slider.value.roundToInt()
    Text(
        if (isScrolled) readPartAt(stop) else "${stop + 1} / ${progress.stopCount}",
        Modifier.clearAndSetSemantics {},
        color = if (isMoving) MaterialTheme.colorScheme.primary else Color.Unspecified,
        style = MaterialTheme.typography.titleMediumEmphasized
    )
    val direction = if (isVertical) LayoutDirection.Rtl else LayoutDirection.Ltr
    CompositionLocalProvider(LocalLayoutDirection provides direction) {
        Slider(
            state = slider,
            onValueChange = {
                slider.value = it
                isMoving = true
            },
            onValueChangeFinished = {
                isMoving = false
                onSeek(slider.value.roundToInt())
            },
            enabled = last > 0,
            track = { SliderDefaults.Track(it, enabled = last > 0, drawTick = { _, _ -> }) },
            modifier =
                Modifier.semantics {
                    contentDescription = if (isScrolled) "読んだ割合" else "ページ"
                    stateDescription = if (isScrolled) readPartAt(stop) else "${last + 1} ページ中 ${stop + 1} ページ"
                }
        )
    }
}
