<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="/assets/logo/logo-dark.svg">
    <img src="/assets/logo/logo.svg" alt="koton" height="48">
  </picture>
</h1>

koton is a Japanese text layout library written in Rust. It sets text with ruby and emphasis marks in vertical or horizontal lines, and follows the line breaking and spacing rules of Japanese typesetting. It returns glyphs and their positions, so that an application can draw them with any graphics library.

## Usage

The example [`minimal`](/crates/koton/examples/minimal.rs) lays two paragraphs out and prints the first page as an SVG image:

```sh
cargo run --example minimal -- font.otf > page.svg
```

koton lays text out with TrueType and OpenType fonts. `Font::substitutions` lists what the layout does in place of the glyphs and values that a font lacks.

## Android

Three libraries bring this layout to apps. `koton-android` and `koton-compose` need Android 12 or later, and none of them depends on Material.

| Library | What it has |
| --- | --- |
| `koton-compose` | A reader for Compose. It loads the font, turns or scrolls the pages, and keeps the place in the text. |
| `koton-pager` | The page turning of the reader alone, for comics and other pages. It has no native library. |
| `koton-android` | The layout, and a painter for `Canvas`. |

This shows a text on vertical pages, with the font in the assets of the app:

```kotlin
package samples

import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import me.yu7400ki.koton.FontSource
import me.yu7400ki.koton.compose.DocumentReader

@Composable
fun NovelScreen(text: String) {
    DocumentReader(text, font = FontSource.asset(LocalContext.current, "NotoSerifJP-Regular.otf"))
}
```

The [examples](android/sample/src/main/kotlin/samples) of the sample app have settings, bookmarks, search results, chapters, the pages of a comic, and a view without Compose.

`koton-android` brings [JNA](https://github.com/java-native-access/jna) into the app, and rules for R8. Its public API is the package `me.yu7400ki.koton` without `me.yu7400ki.koton.ffi`, which has the generated bindings of the Rust code and changes with every version.

The licenses of the crates in the native library are in `META-INF/koton-android/THIRD-PARTY-LICENSES.txt`.

## Status

koton is under development. There is no release, and the API changes without notice.

## Development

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

koton is licensed under either of the [Apache License, Version 2.0](/LICENSE-APACHE) or the [MIT License](/LICENSE-MIT) at your option.

The fonts in `fixtures/fonts` are only for the tests and are not a part of the published package. [Their README](/fixtures/fonts/README.md) states their licenses.
