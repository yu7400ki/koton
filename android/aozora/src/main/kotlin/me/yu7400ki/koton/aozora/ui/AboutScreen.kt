package me.yu7400ki.koton.aozora.ui

import android.content.res.AssetManager
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import me.yu7400ki.koton.aozora.R
import org.json.JSONArray

const val APP_NAME = "青空文庫 by koton"

/** Returns the version of the app. */
@Composable
fun appVersion(): String {
    val context = LocalContext.current
    return context.packageManager.getPackageInfo(context.packageName, 0).versionName.orEmpty()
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
        Column(Modifier.padding(top = 16.dp)) {
            SettingsGroup({ SettingsLink("オープンソースライセンス") { onOpen(Screen(ScreenKind.Licenses)) } })
        }
    }
}

@Composable
private fun Link(label: String, url: String) {
    val uris = LocalUriHandler.current
    // The label starts where the other texts do.
    TextButton({ uris.openUri(url) }, Modifier.offset(x = (-12).dp)) { Text(label) }
}

/**
 * The license of a part of the app by others, or of koton. The build collects them.
 *
 * @property parts the libraries or the crates with the [name] under the [license].
 * @property file the asset with the text of the license.
 */
class License(val name: String, val license: String, val parts: List<String>, val file: String) {
    /** Is unlike those of all other licenses, some of which can have the same name. */
    val id get() = "$name $license"
}

/** Returns all parts of the app in the order of their names. */
fun readLicenses(assets: AssetManager): List<License> {
    val index = JSONArray(assets.open("licenses/index.json").use { it.readBytes().decodeToString() })
    return List(index.length()) {
        val entry = index.getJSONObject(it)
        val parts = entry.getJSONArray("parts")
        License(
            entry.getString("name"),
            entry.getString("license"),
            List(parts.length(), parts::getString),
            "licenses/${entry.getString("file")}"
        )
    }
}

@Composable
fun LicensesScreen(onOpen: (Screen) -> Unit, onBack: () -> Unit) {
    val assets = LocalContext.current.assets
    val licenses = rememberComputed(assets) { readLicenses(assets) }
    TitledList("オープンソースライセンス", onBack) {
        items(licenses.orEmpty(), key = { it.id }) { license ->
            ListRow(
                license.name,
                onClick = { onOpen(Screen(ScreenKind.License, license.id)) },
                details = { Detail(license.license) },
                trailing = { RowIcon(R.drawable.icon_chevron) }
            )
        }
    }
}

/** The text of the [License] with [id]. */
@Composable
fun LicenseScreen(id: String, onBack: () -> Unit) {
    val assets = LocalContext.current.assets
    val license = rememberComputed(assets, id) { readLicenses(assets).find { it.id == id } }
    // An item for each paragraph, because some texts are too long for one.
    val paragraphs =
        rememberComputed(assets, license) {
            license?.let { licenseParagraphs(assets.open(it.file).use { file -> file.readBytes().decodeToString() }) }
        }
    TitledList(license?.name.orEmpty(), onBack) {
        items(paragraphs.orEmpty()) { Paragraph(it) }
    }
}

@Composable
private fun Paragraph(text: String) {
    val style = MaterialTheme.typography.bodySmall
    if (isBox(text)) {
        val scrolled = Modifier.horizontalScroll(rememberScrollState())
        Text(
            text,
            scrolled.padding(16.dp, 6.dp),
            softWrap = false,
            style = style.copy(fontFamily = FontFamily.Monospace)
        )
    } else {
        Text(text, Modifier.padding(16.dp, 6.dp), style = style)
    }
}

/** A list below its [title], which moves to the bar while the list is scrolled. */
@Composable
private fun TitledList(title: String, onBack: () -> Unit, content: LazyListScope.() -> Unit) {
    val state = rememberLazyListState()
    val isScrolled by remember { derivedStateOf { state.firstVisibleItemIndex > 0 } }
    Column(Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))) {
        ScreenBar(title, isScrolled, onBack)
        LazyColumn(state = state, contentPadding = listPadding()) {
            item { ScreenTitle(title, Modifier.padding(16.dp, 8.dp)) }
            content()
        }
    }
}
