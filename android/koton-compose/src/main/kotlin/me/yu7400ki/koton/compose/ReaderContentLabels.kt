package me.yu7400ki.koton.compose

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.res.stringResource
import me.yu7400ki.koton.Block

/**
 * What screen readers call content without words, when nothing else is there to read. A null label is that of koton in
 * the language of the device, which is Japanese or English. Devices in other languages use the English one.
 *
 * Labels with the same values are equal.
 *
 * @param blankPage the name of a page, or of the lines on a screen, without a visible character. The default of null is
 * "Blank page".
 * @param image the name of an image without a [Block.Image.description]. The default of null is "Image".
 */
@Immutable
public class ReaderContentLabels(
    /** The name of a page, or of the lines on a screen, without a visible character. */
    public val blankPage: String? = null,
    /** The name of an image without a [Block.Image.description]. */
    public val image: String? = null
) {
    override fun equals(other: Any?): Boolean =
        other is ReaderContentLabels && blankPage == other.blankPage && image == other.image

    override fun hashCode(): Int = blankPage.hashCode() * 31 + image.hashCode()

    override fun toString(): String = "ReaderContentLabels(blankPage=$blankPage, image=$image)"

    public companion object {
        /** The labels of koton in the language of the device. */
        public val Default: ReaderContentLabels = ReaderContentLabels()
    }
}

/** The names of content without words in the language of the reader. */
internal class ContentNames(val blankPage: String, val image: String)

@Composable
internal fun ReaderContentLabels.names(): ContentNames = ContentNames(
    blankPage = blankPage ?: stringResource(R.string.koton_compose_blank_page),
    image = image ?: stringResource(R.string.koton_compose_image)
)
