package me.yu7400ki.koton.aozora.reader

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.FlowRowScope
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.SliderState
import androidx.compose.material3.Text
import androidx.compose.material3.ToggleButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import me.yu7400ki.koton.aozora.R
import me.yu7400ki.koton.aozora.library.FONT_SIZES
import me.yu7400ki.koton.aozora.library.PageColor
import me.yu7400ki.koton.aozora.library.ReaderSettings
import me.yu7400ki.koton.aozora.library.Spacing
import me.yu7400ki.koton.compose.ReaderMode

/** The names of the ways to lay out the text. */
internal val modeNames =
    mapOf(
        ReaderMode.VerticalPages to "縦書き",
        ReaderMode.HorizontalPages to "横書き",
        ReaderMode.HorizontalScroll to "スクロール"
    )
private val spacings = Spacing.entries.associateWith { it.label }

/** The names of the typefaces, for whether they are serif ones. */
internal val typefaceNames = mapOf(true to "明朝", false to "ゴシック")

/** The choices for how the reader shows the works. Each change is reported at once, also while the thumb moves. */
@Composable
fun ReaderSettingChoices(settings: ReaderSettings, onChange: (ReaderSettings) -> Unit, modifier: Modifier = Modifier) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        FontSizeChoice(settings.fontSizeFor(LocalDensity.current.fontScale)) { onChange(settings.copy(fontSize = it)) }
        Choice("組み方", modeNames, settings.mode) { onChange(settings.copy(mode = it)) }
        Choice("行間", spacings, settings.lines) { onChange(settings.copy(lines = it)) }
        Choice("余白", spacings, settings.margins) { onChange(settings.copy(margins = it)) }
        Choice("書体", typefaceNames, settings.isSerif) { onChange(settings.copy(isSerif = it)) }
        NamedChoice("背景") {
            for (color in PageColor.entries) {
                PageColorButton(color, color == settings.pageColor, Modifier.weight(1f)) {
                    onChange(settings.copy(pageColor = color))
                }
            }
        }
    }
}

@Composable
private fun FontSizeChoice(size: Int, onChange: (Int) -> Unit) {
    val slider = remember {
        SliderState(
            size.toFloat(),
            steps = FONT_SIZES.count() - 2,
            trackRange = FONT_SIZES.first.toFloat()..FONT_SIZES.last.toFloat()
        )
    }
    SideEffect { if (slider.value.roundToInt() != size) slider.value = size.toFloat() }
    Row(verticalAlignment = Alignment.CenterVertically) {
        ChoiceName("文字の大きさ", Modifier.weight(1f))
        Text("$size", Modifier.clearAndSetSemantics {}, style = MaterialTheme.typography.titleSmallEmphasized)
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        StepButton("文字を小さくする", 16.dp, isEnabled = size > FONT_SIZES.first) { onChange(size - 1) }
        Slider(
            state = slider,
            onValueChange = {
                slider.value = it
                if (it.roundToInt() != size) onChange(it.roundToInt())
            },
            track = { SliderDefaults.Track(it, drawTick = { _, _ -> }) },
            modifier =
                Modifier.weight(1f).semantics {
                    contentDescription = "文字の大きさ"
                    stateDescription = "$size"
                }
        )
        StepButton("文字を大きくする", 26.dp, isEnabled = size < FONT_SIZES.last) { onChange(size + 1) }
    }
}

@Composable
private fun StepButton(name: String, letterSize: Dp, isEnabled: Boolean, onClick: () -> Unit) {
    IconButton(onClick = onClick, enabled = isEnabled) {
        Text(
            "あ",
            Modifier.clearAndSetSemantics { contentDescription = name },
            fontSize = with(LocalDensity.current) { letterSize.toSp() }
        )
    }
}

@Composable
private fun <T> Choice(name: String, values: Map<T, String>, selected: T, onSelect: (T) -> Unit) {
    NamedChoice(name) {
        values.entries.forEachIndexed { index, (value, label) ->
            ToggleButton(
                checked = value == selected,
                onCheckedChange = { onSelect(value) },
                modifier = Modifier.weight(shareOf(label)).heightIn(min = 48.dp).semantics { role = Role.RadioButton },
                shapes =
                    when (index) {
                        0 -> ButtonGroupDefaults.connectedLeadingButtonShapes()
                        values.size - 1 -> ButtonGroupDefaults.connectedTrailingButtonShapes()
                        else -> ButtonGroupDefaults.connectedMiddleButtonShapes()
                    },
                contentPadding = PaddingValues(horizontal = 8.dp)
            ) {
                // A button that is narrower than its label goes to the next row.
                Text(label, Modifier.width(IntrinsicSize.Max), maxLines = 1)
            }
        }
    }
}

/** The name of a choice beside its buttons, or above them when the text is large. */
@Composable
private fun NamedChoice(name: String, buttons: @Composable FlowRowScope.() -> Unit) {
    val row: @Composable (Modifier) -> Unit = { modifier ->
        FlowRow(
            modifier.selectableGroup().semantics { contentDescription = name },
            horizontalArrangement = Arrangement.spacedBy(ButtonGroupDefaults.ConnectedSpaceBetween),
            verticalArrangement = Arrangement.spacedBy(4.dp),
            content = buttons
        )
    }
    if (isTextLarge()) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            ChoiceName(name)
            row(Modifier.fillMaxWidth())
        }
    } else {
        Row(verticalAlignment = Alignment.CenterVertically) {
            ChoiceName(name, Modifier.padding(end = 16.dp).weight(1f))
            row(Modifier.weight(3f))
        }
    }
}

/** Whether the user has made the text of the device so large that short names no longer fit side by side. */
@Composable
private fun isTextLarge() = LocalDensity.current.fontScale > 1.15f

/** Returns the share of a row that a button with [label] has. A longer label has more of it when the text is large. */
@Composable
internal fun shareOf(label: String): Float = if (isTextLarge()) label.length + 1f else 1f

@Composable
private fun ChoiceName(name: String, modifier: Modifier = Modifier) {
    Text(
        name,
        modifier.semantics { heading() },
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        maxLines = 1,
        style = MaterialTheme.typography.titleSmall
    )
}

@Composable
private fun PageColorButton(color: PageColor, isSelected: Boolean, modifier: Modifier, onSelect: () -> Unit) {
    val page = color.readerColors
    val ring = if (isSelected) Modifier.border(3.dp, MaterialTheme.colorScheme.primary, CircleShape) else Modifier
    Column(
        modifier
            .clip(RoundedCornerShape(16.dp))
            .selectable(isSelected, role = Role.RadioButton, onClick = onSelect)
            .padding(vertical = 4.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        Box(
            ring
                .padding(5.dp)
                .size(44.dp)
                .background(page.background, CircleShape)
                .border(1.dp, MaterialTheme.colorScheme.outline, CircleShape),
            contentAlignment = Alignment.Center
        ) {
            if (isSelected) Icon(painterResource(R.drawable.icon_check), contentDescription = null, tint = page.text)
        }
        Text(color.label, style = MaterialTheme.typography.labelLarge)
    }
}
