package me.yu7400ki.koton.aozora.reader

import android.content.Context
import android.content.pm.ApplicationInfo
import android.util.Log
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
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
import me.yu7400ki.koton.aozora.text.BookTitle
import me.yu7400ki.koton.aozora.text.CharacterTables
import me.yu7400ki.koton.aozora.text.ImageSize
import me.yu7400ki.koton.aozora.text.readBook
import me.yu7400ki.koton.compose.ReaderMode

/** A [book] made for [mode]. The positions are the same for all modes. */
class OpenedBook(
    val work: WorkInfo,
    val book: Book,
    val mode: ReaderMode,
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

    @Volatile
    private var last: OpenedBook? = null
    private var opening: Opening? = null

    /** The text of a work that is read or fetched. */
    private class Opening(val workId: String, val text: Deferred<OpenedText>)

    /**
     * Returns the saved text of [work], or fetches it. A newer text is fetched in the background for the next time.
     *
     * The fetch goes on when the caller is cancelled, and the next call for [work] waits for it. A call for another work
     * ends it.
     *
     * @param density the number of pixels of the screen for one pixel of an image.
     * @throws FetchException if there is no saved text and it cannot be fetched.
     */
    suspend fun open(work: WorkInfo, mode: ReaderMode, density: Float): OpenedBook {
        val opened = last?.takeIf { it.belongsTo(work) }?.source() ?: textOf(work)
        return mutex.withLock {
            last?.takeIf { it.belongsTo(work) && it.mode == mode && it.density == density }
                ?: withContext(Dispatchers.Default) {
                    OpenedBook(work, read(work, opened, mode, density), mode, opened, density)
                        .also { last = it }
                }
        }
    }

    /** Lets the next call of [open] read the text again, which can have changed. */
    fun close() {
        last = null
    }

    private fun read(work: WorkInfo, opened: OpenedText, mode: ReaderMode, density: Float): Book = readBook(
        opened.files.text,
        characters,
        BookTitle(work.title, work.subtitle, work.authors),
        density,
        isContinuous = mode == ReaderMode.HorizontalScroll,
        isVertical = mode == ReaderMode.VerticalPages,
        imageSize = { name -> opened.files.image(name)?.let { ImageSize.read(it.inputStream()) } },
        onUnknownAnnotation = { if (isDebuggable) Log.d("Aozora", "${work.id}: $it") }
    )

    private suspend fun textOf(work: WorkInfo): OpenedText {
        val opening =
            synchronized(this) {
                opening?.takeIf { it.workId == work.id } ?: run {
                    opening?.text?.cancel()
                    Opening(work.id, scope.async(Dispatchers.Default) { open(work) }).also { opening = it }
                }
            }
        // A text that nobody waits for is read again from the device.
        opening.text.invokeOnCompletion {
            synchronized(this) { if (this.opening === opening) this.opening = null }
        }
        return opening.text.await()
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
