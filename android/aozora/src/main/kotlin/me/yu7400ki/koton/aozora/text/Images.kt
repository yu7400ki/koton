package me.yu7400ki.koton.aozora.text

import android.graphics.BitmapFactory
import java.io.InputStream
import me.yu7400ki.koton.Block

/** The size of an image in pixels. */
class ImageSize(val width: Int, val height: Int) {
    companion object {
        /** Reads the size at the start of an image file, or returns null when it is not an image. */
        fun read(file: InputStream): ImageSize? {
            val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeStream(file, null, options)
            val isImage = options.outWidth > 0 && options.outHeight > 0
            return if (isImage) ImageSize(options.outWidth, options.outHeight) else null
        }
    }
}

/** The images of a work. [density] is the number of pixels of the screen for one pixel of an image. */
internal class Images(private val density: Float, private val sizeOf: (String) -> ImageSize?) {
    /**
     * Returns the image, or null when there is none. It has the width of the annotation and the ratio of the file, from
     * which the annotation can differ.
     */
    fun find(annotation: ImageAnnotation): Block.Image? = sizeOf(annotation.file)?.let { size ->
        val width = (annotation.width ?: size.width) * density
        Block.Image(annotation.file, width, width * size.height / size.width, annotation.description)
    }

    /** Whether the image stands between two paragraphs. The others are signs within a line. */
    fun isFigure(annotation: ImageAnnotation): Boolean =
        (annotation.width ?: sizeOf(annotation.file)?.width ?: Int.MAX_VALUE) > MAX_SIGN_WIDTH

    private companion object {
        const val MAX_SIGN_WIDTH = 60
    }
}
