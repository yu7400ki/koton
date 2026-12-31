package me.yu7400ki.koton.aozora.ui

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.unit.dp

/** The first kana of each row of the table of the kana. */
const val KANA_ROWS = "あかさたなはまやらわ"

/** The width that the rows of a list leave free beside a [KanaIndex]. */
val KanaIndexWidth = 48.dp

/** Returns the heading over the readings that start as [reading] does. */
fun kanaHeading(reading: String): String = reading.take(1).uppercase()

/**
 * Moves a list to the rows of the kana.
 *
 * The whole index is one target, which takes the kana that is nearest to the finger. [onSelect] gets that kana.
 */
@Composable
fun KanaIndex(onSelect: (Char) -> Unit, modifier: Modifier = Modifier) {
    val select by rememberUpdatedState(onSelect)
    Column(
        modifier
            .width(KanaIndexWidth)
            .heightIn(max = 480.dp)
            .fillMaxHeight()
            .pointerInput(Unit) {
                awaitEachGesture {
                    var selected = -1

                    fun selectAt(y: Float) {
                        val nearest = (y / size.height * KANA_ROWS.length).toInt().coerceIn(KANA_ROWS.indices)
                        if (nearest != selected) select(KANA_ROWS[nearest])
                        selected = nearest
                    }
                    val down = awaitFirstDown()
                    down.consume()
                    selectAt(down.position.y)
                    drag(down.id) {
                        it.consume()
                        selectAt(it.position.y)
                    }
                }
            },
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        for (kana in KANA_ROWS) {
            Box(
                Modifier.weight(1f).fillMaxWidth().clearAndSetSemantics {
                    contentDescription = "${kana}行へ移動"
                    role = Role.Button
                    onClick {
                        select(kana)
                        true
                    }
                },
                contentAlignment = Alignment.Center
            ) {
                // Large characters reach into the space of their neighbors on a low screen.
                Text(
                    "$kana",
                    Modifier.wrapContentHeight(unbounded = true),
                    style = MaterialTheme.typography.labelMedium
                )
            }
        }
    }
}
