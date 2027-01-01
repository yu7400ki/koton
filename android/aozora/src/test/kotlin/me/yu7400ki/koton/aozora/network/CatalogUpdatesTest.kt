package me.yu7400ki.koton.aozora.network

import java.io.File
import java.io.FileOutputStream
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.joinAll
import kotlinx.coroutines.runBlocking
import me.yu7400ki.koton.aozora.catalog.Catalog
import me.yu7400ki.koton.aozora.catalog.ListRow
import me.yu7400ki.koton.aozora.catalog.SOSEKI
import me.yu7400ki.koton.aozora.catalog.convertedList
import me.yu7400ki.koton.aozora.catalog.listZip
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class CatalogUpdatesTest {
    @get:Rule
    val directory = TemporaryFolder()

    private val aozora by lazy { FakeAozora(directory.root) }
    private val list = listZip((1..10).map { ListRow("$it", "題$it", "だい", SOSEKI) })
    private val received = mutableListOf<Catalog>()

    @After
    fun close() = aozora.close()

    private fun updates(scope: CoroutineScope, open: ((File) -> FileOutputStream)? = null): CatalogUpdates {
        val files = File(directory.root, "catalog")
        val folder = if (open == null) Folder(files) else Folder(files, open)
        val updater = CatalogUpdater(aozora.client(), folder, { convertedList(list).inputStream() }, { aozora.time })
        return CatalogUpdates(scope, updater, received::add)
    }

    private suspend fun CoroutineScope.finish() = coroutineContext[Job]!!.children.toList().joinAll()

    @Test
    fun tellsOfTheFailureOfARequestedUpdate() = runBlocking {
        val updates = updates(this)
        aozora.respond = { answer(503) }
        updates.check(isRequested = false)
        finish()
        assertNull(updates.problem)
        updates.check(isRequested = true)
        assertTrue(updates.isRunning)
        finish()
        assertFalse(updates.isRunning)
        assertEquals(Problem.Unreachable, updates.problem)

        aozora.respond = { answer(200, list) }
        updates.check(isRequested = true)
        finish()
        assertNull(updates.problem)
        assertEquals(1, received.size)
    }

    @Test
    fun tellsOfTheLackOfSpaceWithoutARequest() = runBlocking {
        val updates = updates(this, ::fullDisk)
        aozora.respond = { answer(200, list) }
        updates.check(isRequested = false)
        finish()
        assertEquals(Problem.OutOfSpace, updates.problem)
        assertEquals(0, received.size)
    }
}
