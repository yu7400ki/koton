package me.yu7400ki.koton.sample

import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import me.yu7400ki.koton.compose.ReaderColors

private val shape = RoundedCornerShape(8.dp)

fun labelStyle(color: Color) = TextStyle(color = color, fontSize = 16.sp)

@Composable
fun LabelButton(label: String, colors: ReaderColors, modifier: Modifier = Modifier, onClick: () -> Unit) {
    Box(
        modifier.clickable(role = Role.Button, onClick = onClick).heightIn(min = 48.dp).widthIn(min = 48.dp)
            .padding(horizontal = 12.dp),
        contentAlignment = Alignment.CenterStart
    ) {
        BasicText(label, style = labelStyle(colors.text))
    }
}

/** A setting with a few values, one of which is [selected]. */
@Composable
fun <T> Choice(title: String, values: Map<T, String>, selected: T, colors: ReaderColors, onSelect: (T) -> Unit) {
    Setting(title, colors) {
        FlowRow(Modifier.selectableGroup(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((value, label) in values) {
                val border = if (value == selected) 2.dp else 0.dp
                Box(
                    Modifier.selectable(value == selected, role = Role.RadioButton) { onSelect(value) }
                        .heightIn(min = 48.dp).border(
                            border,
                            if (value ==
                                selected
                            ) {
                                colors.text
                            } else {
                                Color.Transparent
                            },
                            shape
                        )
                        .padding(horizontal = 12.dp),
                    contentAlignment = Alignment.Center
                ) {
                    BasicText(label, style = labelStyle(colors.text))
                }
            }
        }
    }
}

@Composable
fun Setting(title: String, colors: ReaderColors, content: @Composable () -> Unit) {
    Column(Modifier.padding(vertical = 4.dp)) {
        BasicText(title, Modifier.semantics { heading() }, style = labelStyle(colors.text).copy(fontSize = 13.sp))
        Row(verticalAlignment = Alignment.CenterVertically) { content() }
    }
}
