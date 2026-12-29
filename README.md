# koton

koton is a Japanese text layout library written in Rust. It sets text with ruby and emphasis marks in vertical or horizontal lines, and follows the line breaking and spacing rules of Japanese typesetting. It returns glyphs and their positions, so that an application can draw them with any graphics library.

## Usage

The example [`minimal`](crates/koton/examples/minimal.rs) lays two paragraphs out and prints the first page as an SVG image:

```sh
cargo run --example minimal -- font.otf > page.svg
```

koton lays text out with TrueType and OpenType fonts. `Font::substitutions` lists what the layout does in place of the glyphs and values that a font lacks.

## Status

koton is under development. There is no release, and the API changes without notice.

## License

koton is licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or the [MIT License](LICENSE-MIT) at your option.

The fonts in `fixtures/fonts` are only for the tests and are not a part of the published package. [Their README](fixtures/fonts/README.md) states their licenses.
