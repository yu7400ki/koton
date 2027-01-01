<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/yu7400ki/koton/main/assets/logo/logo-dark.svg">
    <img src="https://raw.githubusercontent.com/yu7400ki/koton/main/assets/logo/logo.svg" alt="koton" height="48">
  </picture>
</h1>

koton is a Japanese text layout library written in Rust. It sets text with ruby and emphasis marks in vertical or horizontal lines, and follows the line breaking and spacing rules of Japanese typesetting. It returns glyphs and their positions, so that an application can draw them with any graphics library. For apps on Android, there are [libraries in Kotlin](https://github.com/yu7400ki/koton#android) with a reader for Compose.

<img src="https://raw.githubusercontent.com/yu7400ki/koton/main/assets/sample/sample.svg" alt="Two pages of vertical Japanese text with a heading, ruby, emphasis marks, upright numbers, turned Latin letters, an illustration, and a note">

The example [`sample`](https://github.com/yu7400ki/koton/blob/main/crates/koton/examples/sample.rs) lays these pages out.

## Usage

```sh
cargo add koton
```

This program lays a paragraph out in pages of 16 vertical lines, and prints what to draw. It needs a Japanese font in the TrueType or OpenType format:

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

The [documentation](https://docs.rs/koton) describes the types, and has examples of a table of contents and of the character at a point. The example [`minimal`](https://github.com/yu7400ki/koton/blob/main/crates/koton/examples/minimal.rs) writes a page as an SVG image, and its module [`svg`](https://github.com/yu7400ki/koton/blob/main/crates/koton/examples/svg/mod.rs) draws the outlines of the glyphs.

## Typesetting

The rules are those of [JLREQ](https://www.w3.org/TR/jlreq/), the requirements for Japanese text layout of the W3C. Where JLREQ gives several methods, koton chooses from those of JLREQ and of the draft [JLREQ-D](https://github.com/w3c/jlreq-d), which is for digital text. Where neither gives one, as for the width of an underline, koton has its own.

About thirty rules differ from what JLREQ prefers, or are in neither document. The reasons are that lines on a screen can be short, that readers change the font size, and that nobody corrects the result by hand. For example, JLREQ prefers to shrink the spaces of a line, and koton shrinks or widens them, whichever changes them less. `LineAdjustment::ShrinkFirst` selects the order of JLREQ.

koton sets:

- pages of vertical or horizontal lines, with columns of the same length and blocks across them, and one continuous surface of horizontal lines
- ruby for whole words and for the parts of a word, emphasis marks, underlines, superscripts, and subscripts
- text at the ends of lines that start with other text, such as the page numbers of a table of contents
- upright and turned characters in vertical lines, and short numbers and other characters side by side in one em
- headings that take several lines, and headings at the start of the lines of their text
- notes at the ends of the pages, after their paragraphs, after the text, or in two small lines within a line
- images with captions, images in place of characters, and tables that continue on other pages

koton does not have:

- text that flows around images
- a continuous surface of vertical lines
- ruby on both sides of the text
- merged cells in tables
- notes beside the lines of horizontal text, or below those of vertical text
- colors for a part of a paragraph
- text spread over a given length (字取り), several short lines within a line (振分け) other than notes, and tab stops other than the end of the line
- text from right to left, hyphens where a Latin word is divided, and formulas
- a parser for HTML or other formats, and a renderer for glyphs

Headers and page numbers are for the application to draw.

## Fonts

koton uses the metrics, the glyphs for vertical text, and the features of the font. `Font::substitutions` lists what the layout does in place of the ones that a font lacks, and `Layout::missing_characters` lists the characters without a glyph. A `FontSet` holds several fonts, such as one for Latin letters.

## Android

Three libraries bring this layout to Android:

- `koton-compose` is a reader for novels and other texts in Compose. It loads the font, turns or scrolls the pages, and keeps the place in the text. It opens notes, reads the text to users of a screen reader, and lets the user select text where the app allows it.
- `koton-pager` turns the pages of comics and of other content in Compose, by swipes, taps, and keys. It has no layout and no native library.
- `koton-android` has the layout and a painter for `Canvas`, for apps that draw the text themselves.

The libraries are on Maven Central, and `koton-compose` brings the other two into the app:

```kts
repositories {
    google()
    mavenCentral()
}

dependencies {
    implementation("me.yu7400ki.koton:koton-compose:0.1.0")
}
```

The others alone are `me.yu7400ki.koton:koton-pager:0.1.0` and `me.yu7400ki.koton:koton-android:0.1.0`. An app that names more than one of the three gives all of them the same version.

`koton-compose` and `koton-android` run on Android 12 (API level 31) or later, and `koton-pager` on Android 5.0 (API level 21) or later. Building with them needs a `compileSdk` of 35 or more, version 8.6.0 or later of the Android Gradle plugin, and Kotlin 2.0.21 or later. `koton-compose` and `koton-pager` need Compose 1.8.3 or later, and do not use Material.

This composable shows a text on vertical pages. The font is a file in the assets of the app, `src/main/assets/NotoSerifJP-Regular.otf`:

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

`buildDocument` makes a text with headings, ruby, notes, images, and tables. A heading has the size of the body, unless its format has another `scale`. This composable starts at the saved position, reports each position where the reader rests, and stays at its place in the text when the font size changes:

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

A `TextPosition` belongs to one document, and consists of the numbers `block`, `offset`, and `note`, which is null in the body. Save it with the id of the chapter, and give that id to `rememberDocumentReaderState`. `rememberSaveable` can hold a `TextPosition` too. While a text is loading, show a document without blocks: the state waits for the text, and reports no position.

koton finds the places of the images, and the app draws the pictures. Without the parameter `image`, a frame with the description stands in the place of each picture. This composable draws the picture for the key of each image, and lets the user select and copy the text:

```kotlin
import androidx.compose.foundation.Image
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.painter.Painter
import androidx.compose.ui.platform.LocalContext
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.buildDocument
import me.yu7400ki.koton.compose.DocumentReader
import me.yu7400ki.koton.compose.rememberReaderSelection

val illustratedText = buildDocument {
    paragraph("　吾輩は猫である。名前はまだ無い。")
    image("cat", width = 600f, height = 400f, description = "縁側で眠る猫")
}

@Composable
fun IllustratedScreen(pictures: Map<String, Painter>) {
    DocumentReader(
        document = illustratedText,
        font = FontSource.asset(LocalContext.current, "NotoSerifJP-Regular.otf"),
        selection = rememberReaderSelection(),
        // Screen readers get the description from the reader.
        image = { Image(pictures.getValue(image.key), contentDescription = null) },
    )
}
```

This one shows the pages of a comic, from the right to the left:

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

The [examples](https://github.com/yu7400ki/koton/tree/main/android/sample/src/main/kotlin/samples) of the sample app have settings, bookmarks, search results, chapters, pages that a pinch enlarges, and a view that draws the pages without Compose.

`koton-android` brings [JNA](https://github.com/java-native-access/jna) into the app, and rules for R8. Its public API is the package `me.yu7400ki.koton` without `me.yu7400ki.koton.ffi`, which has the generated bindings of the Rust code and changes with every version. The licenses of the crates in the native library are in `META-INF/koton-android/THIRD-PARTY-LICENSES.txt`.

## Versions

koton follows [Semantic Versioning](https://semver.org/). Before 1.0, a new minor version can change the API and the result of the layout. The [changelog](https://github.com/yu7400ki/koton/blob/main/CHANGELOG.md) lists the changes.

koton needs Rust 1.88 or later.

## Development

The commands of this section run in a clone of the [repository](https://github.com/yu7400ki/koton). The published package lacks the fonts that the tests read, so `cargo test` does not compile there.

`cargo xtask check` runs the checks of the workspace, and needs the Rust toolchains `stable` and `1.88.0`.

The projects for Android in `android` need JDK 21, the versions 35 and 37.1 of the Android SDK, the version of the NDK in `android/gradle/libs.versions.toml`, and the Rust targets of its four ABIs:

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
cd android
./gradlew check
./gradlew :koton-android:connectedCheck # with a device or an emulator
```

The tests of the last command run with the native library of the debug build. Before a release, this command runs them on the device or the emulator with the one that apps get:

```sh
./gradlew :koton-android:connectedCheck -Pkoton.testBuildType=release
```

`android/sample` is an app with the reader and the examples. This checks it on the device or the emulator, and needs Python 3:

```sh
./gradlew :sample:assembleRelease
python sample/check_on_device.py sample/build/outputs/apk/release/sample-release.apk
```

`android/aozora` is an app that reads the works of Aozora Bunko. [Its README](https://github.com/yu7400ki/koton/blob/main/android/aozora/README.md) describes it.

`tools/consumer` is an app with the oldest versions of the Android Gradle plugin, Gradle, and Kotlin that the libraries support. It takes the libraries from `android/build/repository`:

```sh
./gradlew publishReleasePublicationToBuildRepository
cd ../tools/consumer
./gradlew :app:assembleRelease
```

`fuzz` has targets for [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz), which need a C++ compiler. `cargo xtask check-fuzz` checks them. These commands run them, with the small fonts of the tests as the start of the first one:

```sh
mkdir -p fuzz/corpus/fonts
cargo +nightly fuzz run fonts fuzz/corpus/fonts fixtures/fonts/minimal
cargo +nightly fuzz run documents
cargo +nightly fuzz run lengths
```

On Windows, `PATH` needs the directory of `clang_rt.asan_dynamic-x86_64.dll`, which comes with Visual Studio.

## License

koton is licensed under either of the [Apache License, Version 2.0](https://github.com/yu7400ki/koton/blob/main/LICENSE-APACHE) or the [MIT License](https://github.com/yu7400ki/koton/blob/main/LICENSE-MIT) at your option.

The fonts in `fixtures/fonts` are only for the tests and are not a part of the published package. [Their README](https://github.com/yu7400ki/koton/blob/main/fixtures/fonts/README.md) states their licenses.
