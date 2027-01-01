<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/yu7400ki/koton/main/assets/logo/logo-dark.svg">
    <img src="https://raw.githubusercontent.com/yu7400ki/koton/main/assets/logo/logo.svg" alt="koton" height="48">
  </picture>
</h1>

koton は、Android アプリで縦書きや横書きの小説を表示するリーダー（Kotlin、Jetpack Compose）と、日本語の文章を組む Rust の組版ライブラリである。

<img src="https://raw.githubusercontent.com/yu7400ki/koton/main/assets/sample/sample.svg" alt="縦書きの 2 ページ。見出し、ルビ、圏点、縦中横の数字、横向きの欧文、挿絵、注がある">

## できること

- **縦書きと横書き**: W3C の「日本語組版処理の要件」（JLREQ）に基づき、日本語の文章を縦書きか横書きで組む。
- **ルビや注などの要素**: 語全体や文字ごとのルビ、圏点、縦中横、見出し、各種の注（ページの端、段落の後、本文の後、割注）、画像と説明文、表、段組み、下線、上付きと下付きの文字、目次のページ番号のような行末の文字を組める。
- **ページめくりとスクロール**: 縦書きと横書きの文章をページめくりで、横書きの文章はスクロールでも表示する。漫画や画像のページめくりにも使える。
- **文字の大きさを変えても場所を保つ**: 読者が文字の大きさを変えても、読んでいた場所を保つ。
- **文字の選択と読み上げ**: 注を開く操作とスクリーンリーダーによる読み上げに対応し、アプリが許可した場合には読者が本文の文字を選択できる。
- **描画先を選べる**: Compose の画面だけでなく、Android の `Canvas` や Rust の好きな描画ライブラリでも組版の結果を描ける。

## ライブラリの選び方

| 用途 | ライブラリ |
| --- | --- |
| Compose で小説などの文章のリーダーを作る | `koton-compose` |
| 漫画や画像のページめくりだけを使う（組版を含まない） | `koton-pager` |
| Compose を使わない、または自分で `Canvas` に描く | `koton-android` |
| Rust のプログラムで組版して好きな描画ライブラリで描く | `koton`（クレート） |

## Android で使う

### 導入

`koton-compose` を導入すると、`koton-android` と `koton-pager` も自動で入る。Material には依存しない。

```kts
repositories {
    google()
    mavenCentral()
}

dependencies {
    implementation("me.yu7400ki.koton:koton-compose:0.1.0")
}
```

ほかの 2 つは、`me.yu7400ki.koton:koton-pager:0.1.0` と `me.yu7400ki.koton:koton-android:0.1.0` で単独でも導入できる。複数を指定するときは、版をそろえる。

### 最小の例

koton はフォントを同梱していないため、アプリ側で TrueType か OpenType の日本語フォントを用意する。下の関数は、`src/main/assets/NotoSerifJP-Regular.otf` に置いたフォントを使い、文字列を縦書きのページで表示する。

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

### 見出しやルビのある文章と読んだ位置の保存

下の関数は、見出し、ルビ、注を含む文章を保存した位置から開き、読者が止まった位置の保存と文字の大きさの変更に対応する。位置を表す `TextPosition` は 1 つの文書の中の位置なので、章の ID と一緒に保存する。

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

[使用例の一覧](https://github.com/yu7400ki/koton/tree/main/android/sample/src/main/kotlin/samples)には、設定、しおり、検索結果、章の移動、挿絵、漫画、拡大、Compose を使わない表示の例がある。

### 動作条件

| 項目 | 条件 |
| --- | --- |
| `koton-compose` / `koton-android` | Android 12（API 31）以降 |
| `koton-pager` | Android 5.0（API 21）以降 |
| Compose（`koton-compose` / `koton-pager`） | 1.8.3 以降 |
| `compileSdk` | 35 以上 |
| Android Gradle Plugin | 8.6.0 以降 |
| Kotlin | 2.0.21 以降 |

## Rust で使う

```sh
cargo add koton
```

下のプログラムは、段落を縦書きの 1 行 40 字、1 ページ 16 行で組み、描画する内容を表示する。`Painter` トレイトの実装で、組版の結果を好きな描画先に描く。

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

API の仕様は[API の文書](https://docs.rs/koton)で確認できる。組版の結果を SVG に出力するコードは、[SVG 出力の例](https://github.com/yu7400ki/koton/blob/main/crates/koton/examples/minimal.rs)にある。`koton` クレートは Rust 1.88 以降に対応する。

## 組版の規則

禁則処理、約物の間隔、行の調整は、W3C の「[日本語組版処理の要件](https://www.w3.org/TR/jlreq/)」（JLREQ）に基づく。画面では行が短く、読者が文字の大きさを変えるため、行の調整などの一部は JLREQ とは異なる優先順を使う。たとえば行の空きを調整するときは、詰める場合と広げる場合のうち変化の小さい方を選ぶ。JLREQ の優先順に切り替える設定もある。

画像の周りへの文字の回り込み、縦書きの連続スクロール（縦書きはページ単位で表示する）、本文の両側のルビ、表のセルの結合には対応していない。

## サンプルアプリ

[青空文庫 by koton](https://github.com/yu7400ki/koton/blob/main/android/aozora/README.md)は、`koton-compose` を使って青空文庫の作品を探して読む Android アプリである。青空文庫とは関係のない非公式のアプリである。

## 開発とライセンス

1.0 より前の版では、版が上がると API と組版の結果が変わることがある。各版の変更点は[変更履歴](https://github.com/yu7400ki/koton/blob/main/CHANGELOG.md)で確認できる。開発に参加する人は、[開発ガイド](https://github.com/yu7400ki/koton/blob/main/CONTRIBUTING.md)を参照する。

ライセンスは [Apache License 2.0](https://github.com/yu7400ki/koton/blob/main/LICENSE-APACHE) と [MIT License](https://github.com/yu7400ki/koton/blob/main/LICENSE-MIT) のどちらかを選べる。
