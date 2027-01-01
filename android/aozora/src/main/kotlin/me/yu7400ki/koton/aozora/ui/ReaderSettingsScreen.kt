package me.yu7400ki.koton.aozora.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.aozora.library.ReaderSettings
import me.yu7400ki.koton.aozora.reader.BookFramePolicy
import me.yu7400ki.koton.aozora.reader.ReaderSettingChoices
import me.yu7400ki.koton.aozora.reader.readerColors
import me.yu7400ki.koton.aozora.reader.readerStyle
import me.yu7400ki.koton.aozora.text.bookFonts
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.compose.DocumentSample

/** The choices for the look of the texts, with a text that shows them at once. */
@Composable
fun ReaderSettingsScreen(settings: ReaderSettings, onChange: (ReaderSettings) -> Unit, onBack: () -> Unit) {
    val context = LocalContext.current
    SettingsPage("本文の表示", onBack) {
        Surface(
            shape = RoundedCornerShape(20.dp),
            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)
        ) {
            DocumentSample(
                sampleText,
                remember(context, settings.isSerif) { bookFonts(context, settings.isSerif) },
                Modifier.fillMaxWidth().height(280.dp),
                style = readerStyle(settings),
                colors = settings.pageColor.readerColors,
                framePolicy = BookFramePolicy(settings.margins, 0.dp)
            )
        }
        ReaderSettingChoices(settings, onChange, Modifier.padding(vertical = 16.dp))
        SettingsGroup({
            SettingsSwitch("2 本指で文字の大きさを変更", settings.pinchesFontSize) {
                onChange(settings.copy(pinchesFontSize = it))
            }
        })
    }
}

private val sampleText = buildDocument {
    paragraph {
        text("　海沿いの線路は、夏のあいだだけ列車が一本ふえる。朝の六時に")
        ruby("岬", "みさき")
        text("を出て、昼前に終点へ着く、二両きりの青い列車である。")
    }
    paragraph {
        text("　駅員の")
        ruby("柏木", "かしわぎ")
        text("は、その列車の")
        ruby("時刻表", "じこくひょう")
        text("を、毎年筆で書いた。印刷したものを貼ればよいと言われても、筆を置かなかった。")
    }
    paragraph("「字が細くなってきましたね」")
    paragraph {
        text("　売店の娘がそう言うと、柏木は")
        ruby("硯", "すずり")
        text("に水を足しながら笑った。")
    }
}
