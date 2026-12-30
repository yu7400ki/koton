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

## Status

koton is under development. There is no release, and the API changes without notice.

## Development

`cargo xtask check` runs the checks of the workspace, and needs the Rust toolchains `stable` and `1.88.0`.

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
