package me.yu7400ki.koton.compose

import java.lang.ref.WeakReference
import java.util.concurrent.Executors
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.withContext
import me.yu7400ki.koton.DocumentLayout
import me.yu7400ki.koton.FontSpec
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
