<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/yu7400ki/koton/main/assets/logo/logo-dark.svg">
    <img src="https://raw.githubusercontent.com/yu7400ki/koton/main/assets/logo/logo.svg" alt="koton" height="48">
  </picture>
</h1>

koton は、Rust で書かれた日本語組版レイアウトライブラリです。ルビや圏点を含むテキストを縦書き・横書きで配置し、日本語組版の行分割・字間調整のルールに従ってレイアウトを計算します。結果としてグリフとその配置情報を返すため、アプリケーション側は任意のグラフィックスライブラリで描画できます。

Android アプリ向けには、Jetpack Compose 用のリーダーを含む Kotlin ライブラリ群も用意しています（[Android](#android)）。

<img src="https://raw.githubusercontent.com/yu7400ki/koton/main/assets/sample/sample.svg" alt="見出し、ルビ、圏点、正立の数字、横倒しの欧文、挿絵、注釈を含む縦書き 2 ページの組版サンプル">

上のページはサンプル [`sample`](https://github.com/yu7400ki/koton/blob/main/crates/koton/examples/sample.rs) で組版したものです。

## 組版の仕様と対応範囲

組版ルールは、W3C の日本語組版処理の要件（[JLREQ](https://www.w3.org/TR/jlreq/)）とデジタルテキスト向けの草案（[JLREQ-D](https://github.com/w3c/jlreq-d)）に基づいています。画面上では行が短くなりうること、読者がフォントサイズを変更すること、組版結果を人手で修正しないことを前提に、一部は画面表示向けに調整しています。

### 対応している組版

- 縦書き・横書きのページ組版（同じ長さの段組および段をまたぐブロックに対応）、横書きの連続した 1 面での組版
- 語全体および語の一部に対するルビ、圏点、下線、上付き文字、下付き文字
- 行頭に別テキストがある行の行末配置（目次のページ番号など）
- 縦書き中の文字の正立・横倒し、短い数字などの 1 文字幅（1 em）内での横並び配置
- 本文の数行分を占める見出し（行取り）、本文と同じ行の先頭に置く見出し
- ページ末・段落後・本文末尾の注、行内に 2 行の小文字で組む注
- キャプション付き画像、文字の代わりに配置する画像、複数ページにまたがる表

### 主な未対応機能と制約

- 縦書きの連続した 1 面での組版
- 画像の回り込み、表のセル結合
- テキストの両側へのルビ、段落の一部だけの色指定

ヘッダーやページ番号の描画はアプリケーション側で行います。

## Rust

Rust 1.88 以上が必要です。

```sh
cargo add koton
```

以下は、段落を縦書き 16 行のページに組版し、描画内容を標準出力へ出力する例です。TrueType または OpenType 形式の日本語フォントが必要です（欧文用フォントなどを組み合わせたい場合は、`FontSet` で複数のフォントを指定できます）。

```rust,no_run
use koton::{
    Document, Font, Frame, GlyphRun, Layout, LayoutOptions, Painter, Paragraph, PlacedImage, Shape,
    WritingMode,
};

struct Printer;

impl Painter for Printer {
    fn glyphs(&mut self, run: GlyphRun<'_>) {
        for glyph in run.glyphs() {
            println!("glyph {} at {:?}, size {}", glyph.id(), glyph.transform(), run.size());
        }
    }
    fn rectangle(&mut self, shape: Shape) {
        println!("rectangle {:?}", shape.rect);
    }
    fn ellipse(&mut self, shape: Shape) {
        println!("ellipse {:?}", shape.rect);
    }
    fn image(&mut self, image: PlacedImage<'_>) {
        println!("image {} in {:?}", image.image.key, image.rect);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let font = Font::from_data(std::fs::read("NotoSerifJP-Regular.otf")?, 0)?;

    let mut document = Document::new();
    document.push(Paragraph::new().text("　").ruby("吾輩", "わがはい").text("は猫である。"));

    let frame = Frame::grid(WritingMode::VerticalRl, 40, 16);
    let layout = Layout::new(&document, &font, &LayoutOptions::new(16.0), frame)?;
    for page in layout.pages() {
        page.draw(&mut Printer);
    }
    Ok(())
}
```

各型の詳細や、目次・指定座標にある文字を取得する例は [docs.rs のドキュメント](https://docs.rs/koton) にあります。ページを SVG 画像として書き出す [`minimal`](https://github.com/yu7400ki/koton/blob/main/crates/koton/examples/minimal.rs) と、グリフの輪郭を描画する [`svg`](https://github.com/yu7400ki/koton/blob/main/crates/koton/examples/svg/mod.rs) も参考にしてください。

## Android

Android 向けに、用途に応じた 3 つのライブラリを Maven Central で公開しています。

| ライブラリ | Maven 座標 | 用途 | 対応 Android |
| --- | --- | --- | --- |
| `koton-compose` | `me.yu7400ki.koton:koton-compose:0.1.0` | Compose 向けの小説・テキストリーダー。フォント読み込み、ページめくり／スクロール、読書位置の保持、注釈の表示、スクリーンリーダーによる読み上げ、アプリが許可した範囲でのテキスト選択に対応。`koton-pager` と `koton-android` を含む | Android 12 (API 31) 以上 |
| `koton-pager` | `me.yu7400ki.koton:koton-pager:0.1.0` | 漫画などのコンテンツ向け Compose ページャー（スワイプ・タップ・キー操作対応）。組版機能とネイティブライブラリは含まない | Android 5.0 (API 21) 以上 |
| `koton-android` | `me.yu7400ki.koton:koton-android:0.1.0` | 組版機能と `Canvas` 向けペインターを提供。テキストを自前で描画するアプリ向け | Android 12 (API 31) 以上 |

### 導入と動作要件

`koton-compose` を追加すると、他の 2 つも自動的に取り込まれます。複数を個別に指定する場合は、すべて同じバージョンにしてください。

```kts
repositories {
    google()
    mavenCentral()
}

dependencies {
    implementation("me.yu7400ki.koton:koton-compose:0.1.0")
}
```

ビルドおよび利用の要件は次のとおりです。

- `compileSdk` 35 以上
- Android Gradle Plugin 8.6.0 以上
- Kotlin 2.0.21 以上
- Jetpack Compose 1.8.3 以上（`koton-compose`・`koton-pager` のみ。Material には非依存）

### 縦書きテキストを表示する

`src/main/assets/NotoSerifJP-Regular.otf` にフォントを置いた場合の最小構成です。

```kotlin
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.compose.DocumentReader

@Composable
fun NovelScreen(text: String) {
    DocumentReader(text, font = FontSource.asset(LocalContext.current, "NotoSerifJP-Regular.otf"))
}
```

### 見出し・ルビ・注釈付き文書と読書位置の保持

`buildDocument` で見出し・ルビ・注釈・画像・表を含む文書を組み立てられます（見出しは `scale` を指定しない限り本文と同じサイズになります）。次の例では、保存した読書位置から開き、静止した位置を通知し、フォントサイズを変更しても本文中の位置を保ちます。

```kotlin
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.TextUnit
import kotlinx.coroutines.flow.filterNotNull
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.ParagraphFormat
import me.yu7400ki.koton.TextPosition
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.compose.DocumentReader
import me.yu7400ki.koton.compose.ReaderStyle
import me.yu7400ki.koton.compose.rememberDocumentReaderState

val firstChapter = buildDocument {
    heading(1, "第一章", ParagraphFormat(scale = 1.4f, linesAfter = 1))
    val note = note("夏目漱石「吾輩は猫である」の書き出し。")
    paragraph {
        text("　")
        ruby("吾輩", "わがはい")
        text("は猫である。")
        noteMark("＊", note)
        text("名前はまだ無い。")
    }
}

@Composable
fun FirstChapterScreen(saved: TextPosition, onSave: (TextPosition) -> Unit, fontSize: TextUnit) {
    val state = rememberDocumentReaderState(key = "first", initialPosition = saved)
    LaunchedEffect(state) {
        snapshotFlow { state.settled }.filterNotNull().collect { onSave(it.position) }
    }
    DocumentReader(
        document = firstChapter,
        font = FontSource.asset(LocalContext.current, "NotoSerifJP-Regular.otf"),
        state = state,
        style = ReaderStyle(fontSize = fontSize),
    )
}
```

### 漫画のページめくり（`koton-pager`）

右から左へ漫画のページをめくる例です。

```kotlin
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
```

### 実装例

- [コード例](https://github.com/yu7400ki/koton/tree/main/android/sample/src/main/kotlin/samples): 章の切り替え、挿絵のある文書、漫画のページめくりと次の話への移動、ピンチによる拡大、Compose を使わない View での描画を 1 ファイルで完結させた短い例です。
- [サンプルアプリ](https://github.com/yu7400ki/koton/tree/main/android/sample): 上のコード例に加えて、表示設定、ブックマーク、本文検索、表と段組を備えたリーダーです。
- [青空文庫 by koton](https://github.com/yu7400ki/koton/tree/main/android/aozora): 青空文庫の作品を検索して読むリーダーアプリ（青空文庫とは無関係の非公式アプリ）です。本棚・履歴・しおり・縦書きと横書きの切り替えなどの機能と、青空文庫のテキストを koton の文書に変換するコードを含みます。

## バージョニング

[Semantic Versioning](https://semver.org/) に従います。1.0 未満では、マイナーバージョンの更新で API や組版結果が変わることがあります。変更内容は [CHANGELOG.md](https://github.com/yu7400ki/koton/blob/main/CHANGELOG.md) を参照してください。

## 開発への参加

ビルドやテストなどの開発手順は [CONTRIBUTING.md](https://github.com/yu7400ki/koton/blob/main/CONTRIBUTING.md) にまとめています。

## ライセンス

[Apache License, Version 2.0](https://github.com/yu7400ki/koton/blob/main/LICENSE-APACHE) または [MIT License](https://github.com/yu7400ki/koton/blob/main/LICENSE-MIT) のいずれかを選択して利用できます。
