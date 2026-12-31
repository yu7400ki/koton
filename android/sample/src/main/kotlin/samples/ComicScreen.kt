package samples

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.painter.Painter
import me.yu7400ki.koton.pager.ReaderPager
import me.yu7400ki.koton.pager.rememberReaderPagerState

@Composable
fun ComicScreen(episodeId: String, pages: List<Painter>) {
    ReaderPager(rememberReaderPagerState(key = episodeId) { pages.size }) { page ->
        Image(pages[page], contentDescription = "${page + 1} ページ", modifier = Modifier.fillMaxSize())
    }
}
