package me.yu7400ki.koton.aozora.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import me.yu7400ki.koton.aozora.R
import me.yu7400ki.koton.aozora.library.Place
import me.yu7400ki.koton.aozora.library.Record

/** Returns the result of [compute], which runs in the background after each change of [keys], or null before the first. */
@Composable
fun <T : Any> rememberComputed(vararg keys: Any?, compute: () -> T?): T? {
    val result by produceState<T?>(null, *keys) { value = withContext(Dispatchers.Default) { compute() } }
    return result
}

/** The bar with the button that closes the screen, and with [title] while the screen does not show it itself. */
@Composable
fun ScreenBar(title: String, showsTitle: Boolean, onBack: () -> Unit, actions: @Composable RowScope.() -> Unit = {}) {
    TopAppBar(
        title = {
            val motion = MaterialTheme.motionScheme
            AnimatedVisibility(
                showsTitle,
                enter = fadeIn(motion.defaultEffectsSpec()),
                exit = fadeOut(motion.fastEffectsSpec())
            ) {
                Text(
                    title,
                    Modifier.semantics { heading() },
                    overflow = TextOverflow.Ellipsis,
                    maxLines = 1,
                    style = MaterialTheme.typography.titleLargeEmphasized
                )
            }
        },
        navigationIcon = {
            IconButton(onClick = onBack) { Icon(painterResource(R.drawable.icon_back), contentDescription = "戻る") }
        },
        actions = actions
    )
}

/** The name of what a screen shows, in its content. */
@Composable
fun ScreenTitle(text: String, modifier: Modifier = Modifier) {
    Text(
        text,
        modifier.semantics { heading() },
        style = MaterialTheme.typography.headlineMediumEmphasized
    )
}

/** The [ScreenTitle] of a tab, which is at the same height on all of them, with an [action] at the end. */
@Composable
fun TabTitle(text: String, modifier: Modifier = Modifier, action: @Composable () -> Unit = {}) {
    Row(
        modifier.padding(top = 8.dp).fillMaxWidth().heightIn(min = 48.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        ScreenTitle(text, Modifier.weight(1f))
        action()
    }
}

@Composable
fun Heading(text: String, modifier: Modifier = Modifier) {
    Text(text, modifier.semantics { heading() }, style = MaterialTheme.typography.titleMediumEmphasized)
}

/** A short mark, such as that of a work under copyright. */
@Composable
fun Tag(text: String) {
    Surface(color = MaterialTheme.colorScheme.surfaceContainerHighest, shape = RoundedCornerShape(4.dp)) {
        Text(text, Modifier.padding(horizontal = 6.dp, vertical = 2.dp), style = MaterialTheme.typography.labelSmall)
    }
}

/** The read part before [place]. A work that is opened and not finished has neither 0% nor 100%. */
fun percentOf(place: Place): String = "${(place.fraction * 100).toInt().coerceIn(1, 99)}%"

/** The button that opens the reader for the work of [record], which is null for a work that was never opened. */
@Composable
fun ReadButton(
    record: Record?,
    modifier: Modifier = Modifier,
    shape: Shape = ButtonDefaults.shape,
    onClick: () -> Unit
) {
    Button(onClick, modifier.heightIn(min = 56.dp), shape = shape) {
        Column(Modifier.weight(1f)) {
            val label =
                when {
                    record?.place != null -> "続きを読む"
                    record?.isFinished == true -> "最初から読む"
                    else -> "読む"
                }
            Text(label, style = MaterialTheme.typography.titleMediumEmphasized)
            record?.place?.let { Text(percentOf(it), style = MaterialTheme.typography.bodyMedium) }
        }
        Icon(painterResource(R.drawable.icon_read), contentDescription = null)
    }
}

/** Returns the width that the [ReadButton] needs for its longest label, 最初から読む, on one line. */
@Composable
fun readButtonWidth(): Dp {
    val style = MaterialTheme.typography.titleMediumEmphasized
    val label = with(LocalDensity.current) { (style.fontSize.toDp() + style.letterSpacing.toDp()) * 6 }
    return 24.dp + label + 24.dp + 24.dp
}

/** The space at the end of a list, where the bars of the system are above the content. */
@Composable
fun listPadding(): PaddingValues = WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom).asPaddingValues()

/** Stands in for the rows of a list while the catalog is read. */
@Composable
fun LoadingRows(count: Int = 8) {
    Column(Modifier.fillMaxWidth().clearAndSetSemantics { contentDescription = "読み込み中" }) {
        repeat(count) {
            Column(Modifier.padding(horizontal = 16.dp, vertical = 12.dp)) {
                for (fraction in listOf(0.5f, 0.35f)) {
                    Box(
                        Modifier
                            .padding(vertical = 3.dp)
                            .fillMaxWidth(fraction)
                            .height(14.dp)
                            .background(MaterialTheme.colorScheme.surfaceContainerHighest, CircleShape)
                    )
                }
            }
        }
    }
}

/** A tab without works, which leads to the works to read. */
@Composable
fun EmptyScreen(onDiscover: () -> Unit) {
    Box(Modifier.fillMaxSize().safeDrawingPadding(), contentAlignment = Alignment.Center) {
        Button(onClick = onDiscover) { Text("作品をさがす") }
    }
}
