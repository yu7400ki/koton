# Fonts for the tests

`tools/fonts/build.py` generates every font in this directory.

- `minimal/` has fonts of boxes. `complete.ttf` has all glyphs and tables that the layout uses, and `capitals.ttf` adds `H` and `é` to them. `latin.ttf` and `symbols.ttf` have few glyphs with other heights and another baseline. Each of the others lacks one part of `complete.ttf` or has one with unusual values. They have the license of the repository.
- `KotonTestSerif-Regular.otf` and `KotonTestSans-Regular.otf` are subsets of Noto Serif JP and Noto Sans JP with the characters of the tests and the examples. They have the license in `OFL.txt`, the SIL Open Font License 1.1, and not that of the rest of the repository.

A test or an example with a character that the subsets lack needs new subsets. `fixtures/layouts.txt` names the glyphs by their CIDs, which new subsets keep.
