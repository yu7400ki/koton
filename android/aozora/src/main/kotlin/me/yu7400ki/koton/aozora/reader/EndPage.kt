package me.yu7400ki.koton.aozora.reader

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import me.yu7400ki.koton.aozora.R
import me.yu7400ki.koton.aozora.library.WorkInfo
import me.yu7400ki.koton.compose.EndScope
import me.yu7400ki.koton.compose.ReaderDefaults

/**
 * What stands after the text: the [colophon], and the [next] work of the series if there is one. [text] is the color of
 * the characters on the page.
 */
@Composable
internal fun EndScope.EndPage(
    colophon: List<String>,
    next: WorkInfo?,
    text: Color,
    onReadNext: () -> Unit,
    onBack: () -> Unit
) {
    // A tap for the page before can come after the last page has turned.
    val isReady by produceState(false, restingTop != null) {
        value = false
        if (restingTop != null) {
            delay(SETTLE_MILLIS)
            value = true
        }
    }
    Box(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), contentAlignment = Alignment.TopCenter) {
        ScreenReaderButtons()
        Column(
            Modifier
                .heightIn(min = viewportHeight)
                .padding(top = coveredTop)
                .windowInsetsPadding(ReaderDefaults.contentInsets)
                .widthIn(max = 560.dp)
                .padding(24.dp, 40.dp),
            verticalArrangement = Arrangement.spacedBy(24.dp, Alignment.CenterVertically)
        ) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Icon(painterResource(R.drawable.icon_check), contentDescription = null, tint = text)
                Text(
                    "読み終えました",
                    Modifier.semantics { heading() },
                    color = text,
                    style = MaterialTheme.typography.titleLargeEmphasized
                )
            }
            if (colophon.isNotEmpty()) {
                Text(
                    colophon.joinToString("\n"),
                    color = text.copy(alpha = 0.8f),
                    style = MaterialTheme.typography.bodySmall
                )
            }
            if (next != null) NextWork(next) { if (isReady) onReadNext() }
            TextButton(onClick = { if (isReady) onBack() }, modifier = Modifier.align(Alignment.CenterHorizontally)) {
                Text("作品の画面に戻る")
            }
        }
    }
}

@Composable
private fun NextWork(work: WorkInfo, onRead: () -> Unit) {
    Surface(color = MaterialTheme.colorScheme.surfaceContainerHigh, shape = RoundedCornerShape(28.dp)) {
        Column(Modifier.fillMaxWidth().padding(20.dp)) {
            Text(
                "次の作品",
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                style = MaterialTheme.typography.labelLarge
            )
            Text(work.title, style = MaterialTheme.typography.titleMediumEmphasized)
            if (work.subtitle.isNotEmpty()) Text(work.subtitle, style = MaterialTheme.typography.bodyMedium)
            Button(onClick = onRead, modifier = Modifier.padding(top = 16.dp).fillMaxWidth().heightIn(min = 56.dp)) {
                Icon(
                    painterResource(R.drawable.icon_read),
                    contentDescription = null,
                    modifier = Modifier.size(ButtonDefaults.IconSize)
                )
                Spacer(Modifier.width(ButtonDefaults.IconSpacing))
                Text("次の作品を読む")
            }
        }
    }
}

private const val SETTLE_MILLIS = 500L
