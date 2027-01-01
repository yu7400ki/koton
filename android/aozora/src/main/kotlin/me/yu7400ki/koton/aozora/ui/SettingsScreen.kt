package me.yu7400ki.koton.aozora.ui

import android.text.format.Formatter
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import java.time.ZoneId
import kotlinx.coroutines.launch
import me.yu7400ki.koton.aozora.R
import me.yu7400ki.koton.aozora.catalog.Catalog
import me.yu7400ki.koton.aozora.library.Appearance
import me.yu7400ki.koton.aozora.library.Library
import me.yu7400ki.koton.aozora.library.Settings
import me.yu7400ki.koton.aozora.network.CatalogUpdates
import me.yu7400ki.koton.aozora.network.Problem
import me.yu7400ki.koton.aozora.network.TextStore
import me.yu7400ki.koton.aozora.network.httpDate
import me.yu7400ki.koton.aozora.reader.modeNames
import me.yu7400ki.koton.aozora.reader.typefaceNames

@Composable
fun SettingsScreen(
    settings: Settings,
    catalog: Catalog?,
    updates: CatalogUpdates,
    library: Library,
    texts: TextStore,
    actions: LibraryActions,
    onOpen: (Screen) -> Unit,
    onBack: () -> Unit
) {
    SettingsPage("設定", onBack) {
        SettingsHeading("外観")
        AppearanceChoice(settings.appearance) { settings.appearance = it }
        SettingsHeading("読書")
        val reader = settings.reader
        SettingsGroup(
            {
                val names = listOf(modeNames[reader.mode], typefaceNames[reader.isSerif], reader.pageColor.label)
                SettingsLink("本文の表示", names.joinToString("・")) {
                    onOpen(Screen(ScreenKind.ReaderSettings))
                }
            },
            {
                SettingsSwitch("読書中はスリープしない", reader.keepsScreenOn) {
                    settings.reader = reader.copy(keepsScreenOn = it)
                }
            }
        )
        SettingsHeading("データ")
        SettingsGroup(
            { CatalogRow(catalog, updates) },
            { TextsRow(library, texts) },
            {
                val count = library.history.size
                SettingsRow("履歴", "$count 作品") {
                    if (count > 0) RowButton("すべて削除", onClick = actions::clearHistory)
                }
            }
        )
        SettingsHeading("アプリの情報")
        SettingsGroup({ SettingsLink(APP_NAME, appVersion()) { onOpen(Screen(ScreenKind.About)) } })
    }
}

@Composable
private fun CatalogRow(catalog: Catalog?, updates: CatalogUpdates) {
    val time = catalog?.let { httpDate(it.lastModified) }
    val date = time?.atZone(ZoneId.of("Asia/Tokyo"))?.toLocalDate()?.let { formatDate(it) }.orEmpty()
    val problem =
        when (updates.problem) {
            null -> null
            Problem.Offline -> "オフラインです"
            Problem.OutOfSpace -> "空き容量が足りないため、作品一覧を更新できませんでした"
            else -> "作品一覧を更新できませんでした"
        }
    SettingsRow("作品一覧", date, problem) {
        RowButton(if (updates.isRunning) "確認中" else "更新を確認", isEnabled = !updates.isRunning) {
            updates.check(isRequested = true)
        }
    }
}

@Composable
private fun TextsRow(library: Library, texts: TextStore) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val shelf = library.shelf.map { it.work.id }.toSet()
    val size = Formatter.formatShortFileSize(context, texts.savedSize)
    SettingsRow("保存した本文", "${texts.saved.size} 作品・$size") {
        if (texts.saved.keys.any { it !in shelf }) {
            RowButton("本棚にない作品の\n本文を削除") { scope.launch { texts.deleteUnshelved(library) } }
        }
    }
}

/** A screen with a [title] in the bar and scrolled [content], which is not wider than it is easy to read. */
@Composable
fun SettingsPage(title: String, onBack: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))) {
        ScreenBar(title, showsTitle = true, onBack)
        Column(
            Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(listPadding()),
            horizontalAlignment = Alignment.CenterHorizontally
        ) {
            Column(Modifier.widthIn(max = 720.dp).padding(16.dp, 0.dp, 16.dp, 16.dp), content = content)
        }
    }
}

@Composable
fun SettingsHeading(text: String) = Heading(text, Modifier.padding(top = 20.dp, bottom = 8.dp))

/** Rows that belong together, with one outline around them. */
@Composable
fun SettingsGroup(vararg rows: @Composable () -> Unit) {
    Column(Modifier.clip(RoundedCornerShape(20.dp)), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        for (row in rows) {
            Surface(shape = RoundedCornerShape(4.dp), color = MaterialTheme.colorScheme.surfaceContainer) { row() }
        }
    }
}

/** A row that opens another screen. */
@Composable
fun SettingsLink(title: String, detail: String = "", onClick: () -> Unit) {
    Surface(onClick, color = MaterialTheme.colorScheme.surfaceContainer) {
        Row(
            Modifier.fillMaxWidth().heightIn(min = 64.dp).padding(16.dp, 8.dp),
            horizontalArrangement = Arrangement.spacedBy(16.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            RowTexts(title, detail, Modifier.weight(1f))
            RowIcon(R.drawable.icon_chevron)
        }
    }
}

/** A row that turns something on or off. */
@Composable
fun SettingsSwitch(title: String, isOn: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .toggleable(isOn, role = Role.Switch, onValueChange = onChange)
            .heightIn(min = 64.dp)
            .padding(16.dp, 8.dp),
        horizontalArrangement = Arrangement.spacedBy(16.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        RowTexts(title, "", Modifier.weight(1f))
        Switch(isOn, onCheckedChange = null)
    }
}

@Composable
private fun SettingsRow(title: String, detail: String, problem: String? = null, trailing: @Composable () -> Unit) {
    Column(Modifier.padding(16.dp, 8.dp)) {
        FlowRow(
            Modifier.fillMaxWidth().heightIn(min = 48.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            itemVerticalAlignment = Alignment.CenterVertically
        ) {
            RowTexts(title, detail, Modifier.semantics(mergeDescendants = true) {})
            trailing()
        }
        // The button stays at its place when a problem comes.
        if (problem != null) {
            Text(
                problem,
                Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                color = MaterialTheme.colorScheme.error,
                style = MaterialTheme.typography.bodySmall
            )
        }
    }
}

@Composable
private fun RowTexts(title: String, detail: String, modifier: Modifier = Modifier) {
    Column(modifier) {
        Text(title, style = MaterialTheme.typography.titleMediumEmphasized)
        if (detail.isNotEmpty()) Detail(detail)
    }
}

@Composable
private fun RowButton(label: String, isEnabled: Boolean = true, onClick: () -> Unit) {
    TextButton(onClick, enabled = isEnabled) { Text(label, textAlign = TextAlign.End) }
}

@Composable
private fun AppearanceChoice(selected: Appearance, onSelect: (Appearance) -> Unit) {
    Row(Modifier.selectableGroup(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        for (appearance in Appearance.entries) {
            val isSelected = appearance == selected
            Column(
                Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(16.dp))
                    .selectable(isSelected, role = Role.RadioButton) { onSelect(appearance) },
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                AppearancePreview(appearance, isSelected)
                Text(
                    appearance.label,
                    Modifier.padding(vertical = 8.dp),
                    textAlign = TextAlign.Center,
                    style = MaterialTheme.typography.bodyMedium
                )
            }
        }
    }
}

/** A small screen in the colors of [appearance], or in those of both if it is that of the device. */
@Composable
private fun AppearancePreview(appearance: Appearance, isSelected: Boolean) {
    val context = LocalContext.current
    val light = dynamicLightColorScheme(context)
    val dark = dynamicDarkColorScheme(context)
    val scheme = MaterialTheme.colorScheme
    Surface(
        Modifier.fillMaxWidth().widthIn(max = 160.dp).height(96.dp),
        shape = RoundedCornerShape(16.dp),
        border = if (isSelected) BorderStroke(3.dp, scheme.primary) else BorderStroke(1.dp, scheme.outlineVariant)
    ) {
        Box {
            Canvas(Modifier.matchParentSize()) {
                drawScreen(if (appearance == Appearance.Dark) dark else light)
                if (appearance == Appearance.System) {
                    val lowerHalf =
                        Path().apply {
                            moveTo(size.width, 0f)
                            lineTo(size.width, size.height)
                            lineTo(0f, size.height)
                            close()
                        }
                    clipPath(lowerHalf) { drawScreen(dark) }
                }
            }
            if (isSelected) {
                Surface(
                    Modifier.align(Alignment.BottomEnd).padding(8.dp),
                    shape = CircleShape,
                    color = scheme.primary
                ) { Icon(painterResource(R.drawable.icon_check), contentDescription = null, Modifier.padding(2.dp)) }
            }
        }
    }
}

private fun DrawScope.drawScreen(colors: ColorScheme) {
    drawRect(colors.surface)
    val start = 14.dp.toPx()
    val width = size.width - 2 * start
    val bars =
        listOf(
            Triple(colors.onSurface, 16.dp, 0.4f to 8.dp),
            Triple(colors.secondaryContainer, 34.dp, 1f to 20.dp),
            Triple(colors.primary, 66.dp, 0.4f to 10.dp)
        )
    for ((color, top, shape) in bars) {
        val height = shape.second.toPx()
        drawRoundRect(color, Offset(start, top.toPx()), Size(width * shape.first, height), CornerRadius(height / 2))
    }
}
