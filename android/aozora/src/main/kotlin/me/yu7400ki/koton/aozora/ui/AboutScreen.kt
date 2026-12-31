package me.yu7400ki.koton.aozora.ui

import android.content.Context
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.unit.dp
import java.io.InputStream

const val APP_NAME = "青空文庫 by koton"

/** Returns the version of the app. */
@Composable
fun appVersion(): String {
    val context = LocalContext.current
    return context.packageManager.getPackageInfo(context.packageName, 0).versionName.orEmpty()
}

/** A part of the app by others. [open] opens the text of its license. */
enum class License(val title: String, val detail: String, val open: (Context) -> InputStream) {
    Libraries(
        "koton、JNA、AndroidX、Kotlin、Google Material Icons",
        "Apache License 2.0",
        { it.assets.open("licenses/Apache-2.0.txt") }
    ),
    Crates(
        "koton に含まれる Rust のクレート",
        "",
        { checkNotNull(License::class.java.getResourceAsStream("/META-INF/koton-android/THIRD-PARTY-LICENSES.txt")) }
    ),
    Font(
        "Noto Serif JP",
        "SIL Open Font License 1.1",
        { it.assets.open("fonts/NotoSerifJP-LICENSE.txt") }
    )
}

/** Who made the app, and where its parts come from. */
@Composable
fun AboutScreen(onOpen: (Screen) -> Unit, onBack: () -> Unit) {
    SettingsPage(APP_NAME, onBack) {
        Column(Modifier.padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text("個人が作成した青空文庫の非公式アプリです。")
            Text("作品一覧は、青空文庫「公開中 作家別作品一覧拡充版」（CC BY 4.0）を検索用に加工したものです。")
        }
        Link("一覧の配布元", "https://www.aozora.gr.jp/index_pages/index_top.html")
        Link("CC BY 4.0", "https://creativecommons.org/licenses/by/4.0/deed.ja")
        SettingsHeading("ライセンス")
        val rows =
            License.entries.map { license ->
                @Composable {
                    SettingsLink(license.title, license.detail) { onOpen(Screen(ScreenKind.License, license.name)) }
                }
            }
        SettingsGroup(*rows.toTypedArray())
        SettingsHeading("外字とアクセント文字の表")
        Text(
            "JIS X 0213 の表：Copyright (C) 2001 earthian@tama.or.jp, (C) 2001 I'O, (C) 2006, 2009 Project X0213\n" +
                "アクセント文字の表：aozora2html（CC0 1.0）",
            style = MaterialTheme.typography.bodyMedium
        )
    }
}

@Composable
private fun Link(label: String, url: String) {
    val uris = LocalUriHandler.current
    // The label starts where the other texts do.
    TextButton({ uris.openUri(url) }, Modifier.offset(x = (-12).dp)) { Text(label) }
}

@Composable
fun LicenseScreen(license: License, onBack: () -> Unit) {
    val context = LocalContext.current
    // A line for each paragraph, because the texts are too long for one item.
    val lines =
        rememberComputed(license) { license.open(context).bufferedReader().use { it.readText() }.split("\n\n") }
    Column {
        ScreenBar(license.title, showsTitle = true, onBack)
        LazyColumn(contentPadding = listPadding()) {
            items(lines.orEmpty()) {
                Text(it, Modifier.padding(16.dp, 6.dp), style = MaterialTheme.typography.bodySmall)
            }
        }
    }
}
