package me.yu7400ki.koton.aozora.reader

import android.graphics.Bitmap
import android.graphics.ImageDecoder
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.unit.dp
import java.io.IOException
import java.nio.ByteBuffer
import kotlin.math.min
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import me.yu7400ki.koton.Block
import me.yu7400ki.koton.compose.ReaderColors
import me.yu7400ki.koton.compose.ReaderDefaults

/** Shows [image] in its own colors on white, which most of the images are drawn for. */
@Composable
internal fun BookImage(book: OpenedBook, image: Block.Image, colors: ReaderColors) {
    BoxWithConstraints(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        val width = constraints.maxWidth
        val height = constraints.maxHeight
        // The bitmap has the size of its place and is dropped with it.
        val result by produceState<Result<Bitmap>?>(null, book, image.key, width, height) {
            value =
                withContext(Dispatchers.Default) {
                    try {
                        val file = book.image(image.key) ?: throw IOException("The image ${image.key} is missing.")
                        Result.success(decode(file, width, height))
                    } catch (e: IOException) {
                        Result.failure(e)
                    }
                }
        }
        val bitmap = result?.getOrNull()
        when {
            bitmap != null -> {
                // A sign within a line has the size of a character, without room for a margin.
                val margin = if (minOf(maxWidth, maxHeight) > 64.dp) 4.dp else 0.dp
                Image(
                    bitmap.asImageBitmap(),
                    // The reader tells the description.
                    contentDescription = null,
                    modifier = Modifier.fillMaxSize().background(Color.White).padding(margin)
                )
            }

            result != null -> ReaderDefaults.Image(image, colors)
        }
    }
}

/** Decodes [file] to at most [width] by [height] pixels. */
@Throws(IOException::class)
private fun decode(file: ByteArray, width: Int, height: Int): Bitmap =
    ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(file))) { decoder, info, _ ->
        val scale = min(width.toFloat() / info.size.width, height.toFloat() / info.size.height)
        if (scale < 1) {
            decoder.setTargetSize(
                (info.size.width * scale).roundToInt().coerceAtLeast(1),
                (info.size.height * scale).roundToInt().coerceAtLeast(1)
            )
        }
    }
