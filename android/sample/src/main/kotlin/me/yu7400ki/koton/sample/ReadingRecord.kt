package me.yu7400ki.koton.sample

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.setValue
import androidx.compose.ui.unit.sp
import me.yu7400ki.koton.LineAdjustment
import me.yu7400ki.koton.NotePlacement
import me.yu7400ki.koton.TextAlignment
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.compose.ReaderMode
import me.yu7400ki.koton.compose.ReaderStyle

data class Bookmark(val chapter: Int, val position: TextPosition)

/** The place of the user in each chapter, and the bookmarks. */
@Stable
class ReadingRecord {
    var chapter by mutableIntStateOf(0)
    val positions = mutableStateMapOf<Int, TextPosition>()
    val bookmarks = mutableStateListOf<Bookmark>()

    companion object {
        /** Saves the chapter, the number of positions, and four numbers for each position and bookmark. */
        val Saver: Saver<ReadingRecord, IntArray> =
            Saver(
                save = { record ->
                    val places = record.positions.map { Bookmark(it.key, it.value) } + record.bookmarks
                    val numbers =
                        places.flatMap { (chapter, position) ->
                            listOf(chapter, position.block, position.offset, position.note ?: -1)
                        }
                    intArrayOf(record.chapter, record.positions.size) + numbers
                },
                restore = { saved ->
                    val places =
                        saved.drop(2).chunked(4) { (chapter, block, offset, note) ->
                            Bookmark(chapter, TextPosition(block, offset, note.takeIf { it >= 0 }))
                        }
                    ReadingRecord().apply {
                        chapter = saved[0]
                        places.take(saved[1]).associateTo(positions) { it.chapter to it.position }
                        bookmarks += places.drop(saved[1])
                    }
                }
            )
    }
}

/** The style before the user changes it. */
val StartStyle = ReaderStyle(fontSize = 18.sp, notePlacement = NotePlacement.PageEnd)

val StyleSaver: Saver<ReaderStyle, Any> =
    listSaver(
        save = {
            listOf(
                it.mode.name,
                it.fontSize.value,
                it.alignment.name,
                it.lineAdjustment.name,
                it.hangingPunctuation,
                it.notePlacement.name
            )
        },
        restore = { saved ->
            ReaderStyle(
                mode = ReaderMode.valueOf(saved[0] as String),
                fontSize = (saved[1] as Float).sp,
                alignment = TextAlignment.valueOf(saved[2] as String),
                lineAdjustment = LineAdjustment.valueOf(saved[3] as String),
                hangingPunctuation = saved[4] as Boolean,
                notePlacement = NotePlacement.valueOf(saved[5] as String)
            )
        }
    )
