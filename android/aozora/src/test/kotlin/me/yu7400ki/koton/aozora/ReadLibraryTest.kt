package me.yu7400ki.koton.aozora

import android.content.Context
import android.database.sqlite.SQLiteException
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.runBlocking
import me.yu7400ki.koton.aozora.library.Library
import me.yu7400ki.koton.aozora.library.LibraryDatabase
import me.yu7400ki.koton.aozora.library.WorkInfo
import me.yu7400ki.koton.aozora.network.Folder
import me.yu7400ki.koton.aozora.network.Server
import me.yu7400ki.koton.aozora.network.TextStore
import me.yu7400ki.koton.aozora.network.textZip
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

@RunWith(RobolectricTestRunner::class)
class ReadLibraryTest {
    private val context: Context = RuntimeEnvironment.getApplication()
    private val folder = Folder(File(context.noBackupFilesDir, "texts"))

    init {
        for (id in 1..4) folder.write("$id-2020-01-01.zip", textZip("本文"))
    }

    private val texts = TextStore(Server("", folder, { false }, "http://127.0.0.1"), folder)

    private fun work(id: Int) = WorkInfo("$id", "作品", "", "作者", "https://card", null, "2020-01-01")

    @Test
    fun keepsTheTextsOfTheShelfAndTheHistory() = runBlocking {
        LibraryDatabase(context).use { database ->
            val library = Library.read(database, CoroutineScope(Job()), Dispatchers.Unconfined)
            library.addToShelf(work(1))
            library.open(work(2))
            library.open(work(3))
            library.removeFromHistory(setOf("3"))
            assertEquals(library, readLibrary(texts) { library })
        }
        assertEquals(setOf("1", "2"), texts.saved.keys)
    }

    @Test
    fun keepsAllTextsWhenTheLibraryCannotBeRead() {
        assertThrows(SQLiteException::class.java) {
            runBlocking { readLibrary(texts) { throw SQLiteException("damaged") } }
        }
        assertEquals(4, texts.saved.size)
    }
}
