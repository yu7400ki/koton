package me.yu7400ki.koton

import java.io.File
import java.nio.ByteBuffer

/** The directory of the files that the tests of the Rust workspace share. */
val fixtures = File(checkNotNull(System.getProperty("koton.fixtures")))

/** Returns the data of the font [name], which consists of boxes. */
fun testFont(name: String): ByteBuffer {
    val data = fixtures.resolve("fonts/minimal/$name").readBytes()
    return ByteBuffer.allocateDirect(data.size).put(data).apply { flip() }
}
