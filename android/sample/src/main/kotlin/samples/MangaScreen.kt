package samples

import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.painter.Painter
import kotlinx.coroutines.flow.filterNotNull
import me.yu7400ki.koton.pager.MoveCause
import me.yu7400ki.koton.pager.ReaderPager
import me.yu7400ki.koton.pager.rememberReaderPagerState

@Composable
fun MangaScreen(
    episodeId: String,
    pages: List<Painter>,
    savedPage: Int,
    onSave: (page: Int) -> Unit,
    onToggleControls: () -> Unit,
    onNextEpisode: () -> Unit,
) {
    val state = rememberReaderPagerState(key = episodeId, initialPage = savedPage) { pages.size }
    LaunchedEffect(state) {
        snapshotFlow { state.settled }.filterNotNull().collect { stop ->
            if (stop.cause == MoveCause.User || stop.cause == MoveCause.Jump) onSave(stop.page)
        }
    }
    ReaderPager(
        state = state,
        onCenterTap = onToggleControls,
        overlay = { page -> BasicText("${page + 1} / ${pages.size}", Modifier.align(Alignment.BottomCenter)) },
        end = {
            Box(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
                ScreenReaderButtons()
                BasicText("次の話", Modifier.align(Alignment.Center).clickable(onClick = onNextEpisode))
            }
        },
    ) { page ->
        Image(pages[page], contentDescription = null, modifier = Modifier.fillMaxSize())
    }
}
