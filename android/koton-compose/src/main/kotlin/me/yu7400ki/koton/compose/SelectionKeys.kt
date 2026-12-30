package me.yu7400ki.koton.compose

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isAltPressed
import androidx.compose.ui.input.key.isCtrlPressed
import androidx.compose.ui.input.key.isMetaPressed
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** Lets the keyboard select text through [control] while the text itself, and no part inside of it, has the focus. */
@Composable
internal fun Modifier.selectsTextByKeys(control: SelectionControl): Modifier {
    val scope = rememberCoroutineScope()
    val keys = remember(control, scope) { SelectionKeys(control, scope) }
    return onFocusChanged { keys.isFocused = it.isFocused }.onKeyEvent(keys::handle)
}

private class SelectionKeys(private val control: SelectionControl, private val scope: CoroutineScope) {
    var isFocused = false

    /** The key whose press did something. Its release belongs to that. */
    private var taken: Key? = null

    fun handle(event: KeyEvent): Boolean {
        if (event.type != KeyEventType.KeyDown) {
            val isTaken = event.key == taken
            if (isTaken) taken = null
            return isTaken
        }
        val isTaken = isFocused && !event.isAltPressed && !event.isMetaPressed && press(event)
        if (isTaken) taken = event.key
        return isTaken
    }

    private fun press(event: KeyEvent): Boolean {
        val hasShift = event.isShiftPressed
        val hasCtrl = event.isCtrlPressed
        return when {
            hasShift && !hasCtrl -> {
                val step = stepOf(event.key, control.isVertical)
                val isMoved = step != null && control.moveEnd(step)
                if (isMoved) scope.launch { control.showMovedEnd() }
                isMoved
            }

            hasCtrl && !hasShift && event.key == Key.A -> control.selectAll()

            hasCtrl && !hasShift && event.key == Key.C -> control.copy()

            !hasCtrl && !hasShift && event.key == Key.Escape -> control.clear()

            else -> false
        }
    }
}

/** Returns what an arrow, Home, or End does with a Shift key in lines that are vertical or not. */
private fun stepOf(key: Key, isVertical: Boolean): SelectionStep? = when (key) {
    Key.DirectionDown -> if (isVertical) SelectionStep.NextCharacter else SelectionStep.NextLine
    Key.DirectionUp -> if (isVertical) SelectionStep.PreviousCharacter else SelectionStep.PreviousLine
    Key.DirectionLeft -> if (isVertical) SelectionStep.NextLine else SelectionStep.PreviousCharacter
    Key.DirectionRight -> if (isVertical) SelectionStep.PreviousLine else SelectionStep.NextCharacter
    Key.MoveHome -> SelectionStep.LineStart
    Key.MoveEnd -> SelectionStep.LineEnd
    else -> null
}
