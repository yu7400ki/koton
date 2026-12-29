# Fonts for the tests

`tools/fonts/build.py` generates every font in this directory.

- `minimal/` has fonts of boxes. `complete.ttf` has all glyphs and tables that the layout uses, and each of the others lacks one part of it or has one with unusual values. They have the license of the repository.
- `KotonTestSerif-Regular.otf` and `KotonTestSans-Regular.otf` are subsets of Noto Serif JP and Noto Sans JP with the characters of the tests. They have the license in `OFL.txt`, the SIL Open Font License 1.1, and not that of the rest of the repository.

A test with a character that the subsets lack needs new subsets. They give new numbers to the glyphs, so `fixtures/layouts.txt` has to be recorded again with `cargo xtask compare <crate> --record fixtures/layouts.txt`.
