package me.yu7400ki.koton.compose

import java.lang.ref.WeakReference
import java.util.concurrent.Executors
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.withContext
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.FontSpec
import me.yu7400ki.koton.KotonException
import me.yu7400ki.koton.LoadedFont

/**
 * Lays documents out one at a time on [dispatcher], which runs one thread.
 *
 * It loads each font once for as long as a layout uses it.
 */
internal class Layouts(
    private val dispatcher: CoroutineDispatcher,
    private val load: (FontSpec) -> LoadedFont = LoadedFont::load
) : Typesetter {
    /** The fonts that are in use. Only the thread of [dispatcher] reads and changes them. */
    private val fonts = mutableMapOf<FontSpec, WeakReference<LoadedFont>>()

    override suspend fun layOut(conditions: Conditions): DocumentLayout = withContext(dispatcher) {
        // The library knows neither the unit of the font size nor the ratio that the line height comes from.
        if (!conditions.isFontSizeInSp) {
            throw KotonException(
                KotonException.Reason.InvalidOption,
                "fontSize is in em or unspecified. It has to be in sp, as 20.sp is."
            )
        }
        val ratio = conditions.lineHeightRatio
        if (!ratio.isFinite() || ratio < 1) {
            throw KotonException(
                KotonException.Reason.InvalidOption,
                "lineHeightRatio is $ratio. It has to be a finite number of 1 or more."
            )
        }
        val font = fontOf(conditions.font)
        with(conditions) {
            when (alone) {
                null -> font.layOut(document, options, frame)
                is Alone.Note -> font.layOutNote(document, alone.index, options, frame)
                is Alone.Block -> font.layOutBlock(document, alone.start, options, frame)
            }
        }
    }

    private fun fontOf(font: FontSpec): LoadedFont {
        fonts.values.removeAll { it.get() == null }
        return fonts[font]?.get() ?: load(font).also { fonts[font] = WeakReference(it) }
    }

    companion object {
        /** The layouts of all readers in the process. */
        val Shared: Typesetter by lazy {
            val executor = Executors.newSingleThreadExecutor { Thread(it, "koton-layout").apply { isDaemon = true } }
            Layouts(executor.asCoroutineDispatcher())
        }
    }
}
