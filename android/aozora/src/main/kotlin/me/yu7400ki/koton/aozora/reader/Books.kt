package me.yu7400ki.koton.aozora.reader

import android.content.Context
import android.content.pm.ApplicationInfo
import android.util.Log
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.aozora.library.BookText
import me.yu7400ki.koton.aozora.library.TextVersion
import me.yu7400ki.koton.aozora.library.WorkInfo
import me.yu7400ki.koton.aozora.network.FetchException
import me.yu7400ki.koton.aozora.network.OpenedText
import me.yu7400ki.koton.aozora.network.Problem
import me.yu7400ki.koton.aozora.network.TextSource
import me.yu7400ki.koton.aozora.network.TextStore
import me.yu7400ki.koton.aozora.text.BOOK_VERSION
import me.yu7400ki.koton.aozora.text.Book
import me.yu7400ki.koton.aozora.text.CharacterTables
import me.yu7400ki.koton.aozora.text.ImageSize
import me.yu7400ki.koton.aozora.text.readBook

/** A [book] made for pages or for scrolled text, as [isContinuous] tells. The positions of both are the same. */
class OpenedBook(
    val work: WorkInfo,
    val book: Book,
    val isContinuous: Boolean,
    private val opened: OpenedText,
    internal val density: Float
) {
    val text =
        BookText(
            TextVersion(opened.updated, BOOK_VERSION),
            book.document.blocks.map { (it as? Block.Paragraph)?.text.orEmpty() }
        )

    /** Why the text is not saved, or null when it is. */
    val problem: Problem? get() = opened.problem

    /** Returns the file of an image, or null when the archive of the work lacks it. */
    fun image(name: String): ByteArray? = opened.files.image(name)

    internal fun belongsTo(work: WorkInfo) = this.work.id == work.id

    internal fun source() = opened
}

/** Opens the works. It keeps the last one, so that a rotation of the device neither reads nor fetches it again. */
class Books(private val context: Context, private val texts: TextStore, private val scope: CoroutineScope) {
    private val characters by lazy { CharacterTables.load(context.assets) }
    private val isDebuggable = context.applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0
    private val mutex = Mutex()
    private var last: OpenedBook? = null

    /**
     * Returns the saved text of [work], or fetches it. A newer text is fetched in the background for the next time.
     *
     * @param density the number of pixels of the screen for one pixel of an image.
     * @throws FetchException if there is no saved text and it cannot be fetched.
     */
    suspend fun open(work: WorkInfo, isContinuous: Boolean, density: Float): OpenedBook = mutex.withLock {
        val last = last?.takeIf { it.belongsTo(work) }
        if (last != null && last.isContinuous == isContinuous && last.density == density) return last
        val opened = last?.source() ?: open(work)
        withContext(Dispatchers.Default) {
            val book =
                readBook(
                    opened.files.text,
                    characters,
                    density,
                    isContinuous,
                    imageSize = { name -> opened.files.image(name)?.let { ImageSize.read(it.inputStream()) } },
                    onUnknownAnnotation = { if (isDebuggable) Log.d("Aozora", "${work.id}: $it") }
                )
            OpenedBook(work, book, isContinuous, opened, density).also { this@Books.last = it }
        }
    }

    /** Lets the next call of [open] read the text again, which can have changed. */
    fun close() {
        last = null
    }

    private suspend fun open(work: WorkInfo): OpenedText {
        val source =
            TextSource.of(work.id, work.textUpdated, work.textUrl)
                ?: throw FetchException(Problem.Unusable, "The work has no text on the server.")
        val opened = texts.open(source)
        if (opened.updated < work.textUpdated) {
            scope.launch {
                try {
                    texts.save(source)
                } catch (_: FetchException) {
                    // The saved text can still be read, and the next time tries again.
                }
            }
        }
        return opened
    }
}
