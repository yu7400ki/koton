package samples

import androidx.compose.foundation.Image
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.painter.Painter
import androidx.compose.ui.platform.LocalContext
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.compose.DocumentReader
import me.yu7400ki.koton.compose.rememberReaderSelection

val illustratedText = buildDocument {
    paragraph("　吾輩は猫である。名前はまだ無い。")
    image("cat", width = 600f, height = 400f, description = "縁側で眠る猫")
}

@Composable
fun IllustratedScreen(pictures: Map<String, Painter>) {
    DocumentReader(
        document = illustratedText,
        font = FontSource.asset(LocalContext.current, "NotoSerifJP-Regular.otf"),
        selection = rememberReaderSelection(),
        // Screen readers get the description from the reader.
        image = { Image(pictures.getValue(image.key), contentDescription = null) },
    )
}
