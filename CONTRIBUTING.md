# 開発ガイド

## Rust

Rust のツールチェーンには `stable` と `1.88.0` が必要である。crates.io のパッケージにはテスト用のフォントが入っていないため、テストは複製したリポジトリで実行する。下のコマンドは Rust 全体の検査を実行する。

```sh
cargo xtask check
```

## Android

`android` のビルドには、JDK 21、Android SDK の 35 と 37.1、`android/gradle/libs.versions.toml` に記載された版の NDK、4 つの ABI の Rust ターゲットが必要である。下のコマンドはターゲットを追加し、Android の検査を実行する。最後の行は、端末かエミュレーターを接続した状態で実行する。

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
cd android
./gradlew check
./gradlew :koton-android:connectedCheck # with a device or an emulator
```

リリースの前には、下のコマンドを使い、アプリに入るものと同じリリース用のネイティブライブラリを端末で検査する。

```sh
./gradlew :koton-android:connectedCheck -Pkoton.testBuildType=release
```

`tools/consumer` は、対応する最も古い版の Android Gradle Plugin、Gradle、Kotlin でライブラリを使用するアプリである。下のコマンドは、`android` でライブラリを出力してから、このアプリをビルドする。

```sh
./gradlew publishReleasePublicationToBuildRepository
cd ../tools/consumer
./gradlew :app:assembleRelease
```

## サンプルアプリ

`android/sample` は、リーダーと使用例のアプリである。端末での動作確認には Python 3 が必要である。下のコマンドは、リポジトリの `android` から端末での動作を確認する。

```sh
./gradlew :sample:assembleRelease
python sample/check_on_device.py sample/build/outputs/apk/release/sample-release.apk
```

`android/aozora` は、青空文庫の作品を読むアプリである。詳細は[android/aozora の説明](android/aozora/README.md)にある。

## ファジング

`fuzz` には [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) のターゲットがあり、C++ のコンパイラーが必要である。`cargo xtask check-fuzz` はターゲットのコンパイルなどを検査し、下のコマンドがファジングを実行する。

```sh
mkdir -p fuzz/corpus/fonts
cargo +nightly fuzz run fonts fuzz/corpus/fonts fixtures/fonts/minimal
cargo +nightly fuzz run documents
cargo +nightly fuzz run lengths
```

最初のターゲットは、テスト用の小さなフォントを入力の初期値に使う。Windows では、Visual Studio に付属する `clang_rt.asan_dynamic-x86_64.dll` のフォルダーを `PATH` に加える必要がある。

## リリース

リリースの進め方は[リリース手順](RELEASING.md)を参照する。
