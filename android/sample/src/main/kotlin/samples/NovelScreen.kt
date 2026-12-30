package samples

import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.compose.DocumentReader

@Composable
fun NovelScreen(text: String) {
    DocumentReader(text, font = FontSource.asset(LocalContext.current, "NotoSerifJP-Regular.otf"))
}
