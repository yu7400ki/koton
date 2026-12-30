package me.yu7400ki.koton.compose

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.traversalIndex
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.roundToIntRect
import kotlin.math.ceil
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.Koton
import me.yu7400ki.koton.TextAlignment

/**
 * Returns whether plain text stands in for a layout.
 *
 * It does in a preview, and in a test on the JVM without the native library, which [isAvailable] tells. On a device,
 * whose virtual machine is named Dalvik, a missing library is an error of the app.
 */
internal fun usesSubstitute(isPreview: Boolean, machine: String?, isAvailable: () -> Boolean): Boolean =
    isPreview || (machine != "Dalvik" && !isAvailable())

/** Whether this process has nothing to lay text out with, but can show plain text. */
internal val hasOnlySubstitute: Boolean by lazy {
    usesSubstitute(isPreview = false, System.getProperty("java.vm.name")) { Koton.isAvailable }
}

/**
 * The blocks of [request] from [firstBlock] on as plain text in horizontal lines, in the area that a layout would have.
 * [modifier] is applied to that area.
 */
@Composable
internal fun SubstituteText(request: LayoutRequest, firstBlock: Int, look: TextLook, modifier: Modifier = Modifier) {
    val (document, _, _, options) = request.conditions
    val density = LocalDensity.current
    val style =
        with(density) {
            TextStyle(
                color = look.colors.text,
                fontSize = options.fontSize.toSp(),
                lineHeight = options.lineHeight.toSp(),
                textAlign = if (options.alignment == TextAlignment.Justify) TextAlign.Justify else TextAlign.Start
            )
        }
    val blocks =
        remember(document, firstBlock, request.size.height, options.lineHeight) {
            // Each paragraph takes a line at least.
            document.blocks.drop(firstBlock).take(ceil(request.size.height / options.lineHeight).toInt() + 1)
        }
    val area = Rect(Offset(request.left, request.top), request.size).roundToIntRect()
    Column(
        Modifier.placedAt(area).then(modifier).clipToBounds().semantics {
            isTraversalGroup = true
            traversalIndex = -1f
        }
    ) {
        for (block in blocks) {
            when (block) {
                is Block.Paragraph -> BasicText(remember(block) { block.textWithRuby() }, style = style)

                is Block.Image ->
                    Box(Modifier.aspectRatio(block.aspectRatio)) {
                        VisibleImage(block, block.description, look, order = 0f, Modifier)
                    }
            }
        }
    }
}

/** The text with each ruby in parentheses after its characters. */
private fun Block.Paragraph.textWithRuby(): String = buildString {
    for (run in runs) {
        append(text, run.start, run.end)
        run.ruby?.let { append("（${it.text}）") }
    }
}

/** The width in relation to the height, which is that of a square while the size is unknown. */
private val Block.Image.aspectRatio: Float
    get() {
        val width = width ?: return 1f
        val height = height ?: return 1f
        return (width / height).takeIf { it.isFinite() && it > 0 } ?: 1f
    }
