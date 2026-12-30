package me.yu7400ki.koton.sample

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.tooling.preview.Preview
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.KotonException
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.compose.DocumentReader
import me.yu7400ki.koton.compose.DocumentSample
import me.yu7400ki.koton.compose.ReaderDefaults
import me.yu7400ki.koton.compose.ReaderMode
import me.yu7400ki.koton.compose.ReaderStyle

private val document = buildDocument {
    paragraph {
        text("　")
        ruby("東雲", "しののめ")
        text("の空が、少しずつ明るくなっていた。")
    }
    image("lighthouse", 300f, 200f, "灯台の絵")
    paragraph("「もうすぐ船が来る」")
}

@Composable
private fun font() = FontSource.asset(LocalContext.current, "NotoSerifJP-Regular.otf")

@Preview(widthDp = 360, heightDp = 640, showBackground = true)
@Composable
private fun ReaderPreview() = DocumentReader(document, font(), Modifier.fillMaxSize())

@Preview(widthDp = 360, heightDp = 640, showBackground = true)
@Composable
private fun ScrollPreview() = DocumentReader(document, font(), style = ReaderStyle(mode = ReaderMode.HorizontalScroll))

@Preview(widthDp = 300, heightDp = 200, showBackground = true)
@Composable
private fun SamplePreview() = DocumentSample(document, font())

@Preview(widthDp = 360, heightDp = 200, showBackground = true)
@Composable
private fun FailurePreview() = ReaderDefaults.Failure(
    KotonException(KotonException.Reason.FontNotFound),
    retry = {},
    colors = ReaderDefaults.colors()
)
