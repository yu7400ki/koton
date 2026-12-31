package me.yu7400ki.koton.aozora.library

import android.content.ContentValues
import android.content.Context
import android.database.Cursor
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper
import androidx.core.content.contentValuesOf
import androidx.core.database.getIntOrNull
import androidx.core.database.getLongOrNull
import androidx.core.database.getStringOrNull
import me.yu7400ki.koton.TextPosition

private const val PLACE_COLUMNS =
    "block INTEGER, block_offset INTEGER, place_updated TEXT, conversion INTEGER, quote TEXT, fraction REAL"

/** The file with the records and the bookmarks. */
class LibraryDatabase(context: Context) : SQLiteOpenHelper(context, "library.db", null, 1) {
    override fun onCreate(db: SQLiteDatabase) {
        db.execSQL(
            "CREATE TABLE records (id TEXT PRIMARY KEY, title TEXT NOT NULL, subtitle TEXT NOT NULL, " +
                "authors TEXT NOT NULL, card_url TEXT NOT NULL, text_url TEXT, text_updated TEXT NOT NULL, " +
                "shelved_at INTEGER, opened_at INTEGER, in_history INTEGER NOT NULL, $PLACE_COLUMNS, " +
                "length INTEGER, finished_at INTEGER)"
        )
        db.execSQL(
            "CREATE TABLE bookmarks (id INTEGER PRIMARY KEY, work_id TEXT NOT NULL, $PLACE_COLUMNS, " +
                "excerpt TEXT NOT NULL, created_at INTEGER NOT NULL)"
        )
    }

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) = Unit

    fun records(): List<Record> = readAll("records") {
        Record(
            WorkInfo(
                text("id")!!,
                text("title")!!,
                text("subtitle")!!,
                text("authors")!!,
                text("card_url")!!,
                text("text_url"),
                text("text_updated")!!
            ),
            shelvedAt = long("shelved_at"),
            openedAt = long("opened_at"),
            isInHistory = int("in_history") == 1,
            place = place(),
            length = int("length"),
            finishedAt = long("finished_at")
        )
    }

    fun bookmarks(): List<Bookmark> = readAll("bookmarks") {
        Bookmark(long("id")!!, text("work_id")!!, place()!!, text("excerpt")!!, long("created_at")!!)
    }

    private fun <T> readAll(table: String, read: Cursor.() -> T): List<T> =
        readableDatabase.query(table, null, null, null, null, null, null).use { cursor ->
            List(cursor.count) {
                cursor.moveToNext()
                cursor.read()
            }
        }
}

internal fun SQLiteDatabase.save(record: Record) = replaceRow(
    "records",
    contentValuesOf(
        "id" to record.work.id,
        "title" to record.work.title,
        "subtitle" to record.work.subtitle,
        "authors" to record.work.authors,
        "card_url" to record.work.cardUrl,
        "text_url" to record.work.textUrl,
        "text_updated" to record.work.textUpdated,
        "shelved_at" to record.shelvedAt,
        "opened_at" to record.openedAt,
        "in_history" to record.isInHistory,
        "length" to record.length,
        "finished_at" to record.finishedAt
    ),
    record.place
)

internal fun SQLiteDatabase.save(bookmark: Bookmark) = replaceRow(
    "bookmarks",
    contentValuesOf(
        "id" to bookmark.id,
        "work_id" to bookmark.workId,
        "excerpt" to bookmark.excerpt,
        "created_at" to bookmark.createdAt
    ),
    bookmark.place
)

internal fun SQLiteDatabase.deleteBookmark(id: Long) {
    delete("bookmarks", "id = ?", arrayOf(id.toString()))
}

private fun SQLiteDatabase.replaceRow(table: String, values: ContentValues, place: Place?) {
    if (place != null) {
        values.putAll(
            contentValuesOf(
                "block" to place.position.block,
                "block_offset" to place.position.offset,
                "place_updated" to place.version.updated,
                "conversion" to place.version.conversion,
                "quote" to place.quote,
                "fraction" to place.fraction
            )
        )
    }
    replaceOrThrow(table, null, values)
}

private fun Cursor.text(column: String) = getStringOrNull(getColumnIndexOrThrow(column))

private fun Cursor.int(column: String) = getIntOrNull(getColumnIndexOrThrow(column))

private fun Cursor.long(column: String) = getLongOrNull(getColumnIndexOrThrow(column))

private fun Cursor.place(): Place? {
    val block = int("block") ?: return null
    return Place(
        TextPosition(block, int("block_offset")!!),
        TextVersion(text("place_updated")!!, int("conversion")!!),
        text("quote")!!,
        getDouble(getColumnIndexOrThrow("fraction"))
    )
}
