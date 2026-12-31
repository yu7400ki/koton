package me.yu7400ki.koton.aozora.network

import android.system.ErrnoException
import android.system.OsConstants
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.nio.file.Files
import java.nio.file.StandardCopyOption

/** The files in [directory], each of which is always whole. */
class Folder(private val directory: File, private val open: (File) -> FileOutputStream = ::FileOutputStream) {
    @get:Synchronized
    val names: List<String> get() = directory.list().orEmpty().toList()

    fun file(name: String) = File(directory, name)

    /**
     * Makes [bytes] the content of a file. The file keeps its content when this fails or the app ends before it does.
     *
     * @throws FetchException if the file cannot be written.
     */
    @Synchronized
    fun write(name: String, bytes: ByteArray) {
        val part = file("$name.part")
        try {
            directory.mkdirs()
            open(part).use {
                it.write(bytes)
                it.fd.sync()
            }
            Files.move(
                part.toPath(),
                file(name).toPath(),
                StandardCopyOption.ATOMIC_MOVE,
                StandardCopyOption.REPLACE_EXISTING
            )
        } catch (e: IOException) {
            part.delete()
            throw FetchException(if (e.isOutOfSpace()) Problem.OutOfSpace else Problem.NotSaved, "No file $name.", e)
        }
    }

    @Synchronized
    fun delete(name: String) {
        file(name).delete()
    }

    fun writeNumber(name: String, number: Long) = write(name, number.toString().toByteArray())

    /** Returns the number in a file, or null when there is none. */
    fun readNumber(name: String): Long? = readText(name)?.toLongOrNull()

    /** Returns the content of a file, or null when there is none. */
    fun readText(name: String): String? = try {
        file(name).readText()
    } catch (_: IOException) {
        null
    }

    private fun IOException.isOutOfSpace() = generateSequence<Throwable>(this) { it.cause }.any {
        it is ErrnoException && (it.errno == OsConstants.ENOSPC || it.errno == OsConstants.EDQUOT)
    }
}
