# コントリビューションガイド

koton の開発に参加する方向けに、環境構築と各種チェック・テストの手順をまとめています。

## はじめに

このドキュメントのコマンドは、[リポジトリ](https://github.com/yu7400ki/koton)をクローンしたディレクトリ内で実行します。

公開されているパッケージにはテストが読み込むフォントが含まれていないため、`cargo test` はコンパイルできません。テストやチェックを行う際は、必ずリポジトリをクローンして作業してください。

変更する領域に合わせて、該当するセクションを参照してください。

- **Rust ワークスペース**（リポジトリのルート）: ワークスペース全体のチェック
- **Android プロジェクト**（`android`・`tools/consumer`）: ライブラリやアプリのビルド・テスト・互換性確認
- **ファジング**（`fuzz`）: [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) ターゲットのチェックと実行
- **Web サイト**（`site`）: koton の紹介サイトの開発とビルド

## Rust ワークスペースのチェック

### 必要な環境

- Rust ツールチェーン: `stable` および `1.88.0`

### 実行手順

**実行ディレクトリ:** リポジトリのルート

ワークスペース全体のチェックを実行します。

```sh
cargo xtask check
```

## Android プロジェクトの開発とテスト

`android` 配下にある Android 向けプロジェクトの環境構築とテスト手順です。

### 必要な環境

- JDK 21
- Android SDK 35 および 37.1
- NDK（バージョンは [android/gradle/libs.versions.toml](android/gradle/libs.versions.toml) を参照）
- Android の 4 つの ABI 向け Rust ターゲット

**実行ディレクトリ:** リポジトリのルート

次のコマンドで、4 つの ABI 向けの Rust ターゲットを追加します。

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
```

### ビルドとテスト

**実行ディレクトリ:** `android`

プロジェクトのチェックを実行します。

```sh
./gradlew check
```

実機またはエミュレータを接続した状態で、`koton-android` のテストを実行します。

```sh
./gradlew :koton-android:connectedCheck
```

上のコマンドはデバッグビルドのネイティブライブラリを使ってテストを実行します。アプリに組み込まれるネイティブライブラリを使って実機またはエミュレータでテストしたい場合（リリース前の確認など）は、次のコマンドを実行します。

```sh
./gradlew :koton-android:connectedCheck -Pkoton.testBuildType=release
```

### サンプルアプリの動作確認

`android/sample` は、リーダーとサンプルを収めたアプリです。実機またはエミュレータでの確認には **Python 3** が必要です。

**実行ディレクトリ:** `android`

```sh
./gradlew :sample:assembleRelease
python sample/check_on_device.py sample/build/outputs/apk/release/sample-release.apk
```

### 最古のサポート環境でのビルド確認

`tools/consumer` は、ライブラリがサポートする最も古いバージョンの Android Gradle プラグイン、Gradle、Kotlin を使ったアプリです。ライブラリは `android/build/repository` から取得します。

**実行ディレクトリ:** `android`（`android/build/repository` にライブラリを出力したあと、`tools/consumer` へ移動してビルドします）

```sh
./gradlew publishReleasePublicationToBuildRepository
cd ../tools/consumer
./gradlew :app:assembleRelease
```

### 青空文庫アプリ

`android/aozora` は、青空文庫の作品を読むアプリです。詳細は [android/aozora/README.md](android/aozora/README.md) を参照してください。

## ファジング

`fuzz` には [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) のターゲットがあります。

### 必要な環境

- C++ コンパイラ
- Windows の場合: Visual Studio に付属する `clang_rt.asan_dynamic-x86_64.dll` があるディレクトリを `PATH` に含める必要があります

### ターゲットのチェック

**実行ディレクトリ:** リポジトリのルート

```sh
cargo xtask check-fuzz
```

### ファジングの実行

**実行ディレクトリ:** リポジトリのルート

最初のターゲット（`fonts`）は、テスト用の小さなフォント（`fixtures/fonts/minimal`）を初期入力として実行します。

```sh
mkdir -p fuzz/corpus/fonts
cargo +nightly fuzz run fonts fuzz/corpus/fonts fixtures/fonts/minimal
cargo +nightly fuzz run documents
cargo +nightly fuzz run lengths
```

## Web サイト

`site` には koton の紹介サイトがあります。koton を WebAssembly にしてブラウザーで動かします。

### 必要な環境

- Node.js 24.2 以降
- pnpm 12
- Rust ツールチェーン `stable`
- Rust ターゲット `wasm32-unknown-unknown`（`rustup target add wasm32-unknown-unknown` で追加）

### セットアップ

**実行ディレクトリ:** `site`

```sh
pnpm install
pnpm run assets
```

`pnpm run assets` は WebAssembly、見本用のフォント、組版見本の画像、ライセンスの一覧を `site/src/generated` に生成します。`site/wasm`、`crates/koton`、`site/src/copy.json` を変更したときは、もう一度実行します。

### 開発用サーバーの起動

**実行ディレクトリ:** `site`

```sh
pnpm run dev
```

### チェックとビルド

**実行ディレクトリ:** `site`

整形と型の検査:

```sh
pnpm run check
```

ビルド:

```sh
pnpm run build
```

ビルドしたサイトの表示:

```sh
pnpm run preview
```
