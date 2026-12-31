# Sample

`sample.svg` shows two pages that koton laid out, and is at the top of the README of the repository. This command writes it:

```sh
cargo run --example sample -- fixtures/fonts/KotonTestSerif-Regular.otf > assets/sample/sample.svg
```

The font is a subset of Noto Serif JP, and a sample with other characters needs [a new subset](../../fixtures/fonts/README.md). `cargo xtask check` fails when a change of the layout makes the image out of date.

## License

The text and the illustration are in the example `sample`. They were generated with an AI model for this repository, and are under the licenses of koton.

The letters are outlines of Noto Serif JP, which has the SIL Open Font License 1.1. That license does not apply to documents made with the font.
