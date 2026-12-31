# 青空文庫 by koton

A sample app that reads the works of [Aozora Bunko](https://www.aozora.gr.jp/) with koton. It has no connection with Aozora Bunko.

The package `me.yu7400ki.koton.aozora.text` turns a text file of Aozora Bunko into a document of koton. This composable shows the text file of a work:

```kotlin
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import me.yu7400ki.koton.aozora.text.Book
import me.yu7400ki.koton.aozora.text.CharacterTables
import me.yu7400ki.koton.aozora.text.bookFonts
import me.yu7400ki.koton.aozora.text.readBook
import me.yu7400ki.koton.compose.DocumentReader

@Composable
fun WorkText(file: ByteArray) {
    val context = LocalContext.current
    val fonts = remember(context) { bookFonts(context) }
    val book by produceState<Book?>(null, file) {
        value = withContext(Dispatchers.Default) { readBook(file, CharacterTables.load(context.assets)) }
    }
    book?.let { DocumentReader(it.document, fonts) }
}
```

The headings and the bold characters of the document use the font with the name `BOLD_FONT`. A `FontSet` other than that of `bookFonts` needs a font with this name:

```kotlin
import android.content.Context
import me.yu7400ki.koton.FontSet
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.aozora.text.BOLD_FONT

fun ownFonts(context: Context): FontSet = FontSet(
    body = FontSource.asset(context, "fonts/Body.otf"),
    named = mapOf(BOLD_FONT to FontSource.asset(context, "fonts/Bold.otf"))
)
```

## Tests

The unit tests read texts that were written for them. With the property `aozoraTexts`, they also read each `.txt` file in a directory, and compare the text of its document with the file:

```sh
./gradlew :aozora:testDebugUnitTest -PaozoraTexts=<directory> --tests "*WorksTest" --info
```

## Third-party files

The MIT and Apache-2.0 licenses of this repository do not apply to these files.

| Files in `src/main/assets` | Source | License |
| --- | --- | --- |
| `catalog.tsv.gzip` | [The list of all works with their people](https://www.aozora.gr.jp/index_pages/person_all.html) of Aozora Bunko, 公開中 作家別作品一覧拡充版. The app needs a part of its columns, so they were chosen and converted to another form, with keys for the search. `build.gradle.kts` has the commands that renew it | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/deed.ja) |
| `fonts/NotoSerifJP-Regular.otf` | Noto Serif JP 2.003, [`Serif/SubsetOTF/JP/NotoSerifJP-Regular.otf`](https://github.com/notofonts/noto-cjk/blob/Serif2.003/Serif/SubsetOTF/JP/NotoSerifJP-Regular.otf) of the tag `Serif2.003` of noto-cjk, without changes. SHA-256: `2c9a12dbd4f2408c4610c7ee84a108b62d7236c3775baed618c64d9cb44b2f04`. © 2017-2024 Adobe | [SIL Open Font License 1.1](src/main/assets/fonts/NotoSerifJP-LICENSE.txt) |
| `characters/jisx0213.tsv` | The EUC-JIS-2004 table of [Project X0213](http://x0213.org/codetable/), `euc-jis-2004-std.txt`. Copyright (C) 2001 earthian@tama.or.jp, (C) 2001 I'O, (C) 2006, 2009 Project X0213 | "You can use, modify, distribute this table freely." |
| `characters/accents.tsv` | [`yml/accent_table.yml`](https://github.com/aozorahack/aozora2html/blob/master/yml/accent_table.yml) of aozora2html | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) |

The images `src/main/res/drawable/icon_*.xml` are [Material Icons](https://github.com/google/material-design-icons) of Google, under the [Apache License 2.0](src/main/assets/licenses/Apache-2.0.txt).

This builds the tables, and needs Python 3:

```sh
python tables.py euc-jis-2004-std.txt accent_table.yml
```
