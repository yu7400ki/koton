# 青空文庫 by koton

A sample app that reads the works of [Aozora Bunko](https://www.aozora.gr.jp/) with koton. It has no connection with Aozora Bunko.

The package `me.yu7400ki.koton.aozora.text` turns a text file of Aozora Bunko into a document of koton. `readBook` is its entry.

## Tests

The unit tests read texts that were written for them. With the property `aozoraTexts`, they also read each `.txt` file in a directory, and compare the text of its document with the file:

```sh
./gradlew :aozora:testDebugUnitTest -PaozoraTexts=<directory> --tests "*WorksTest" --info
```

## Third-party files

| Files in `src/main/assets` | Source | License |
| --- | --- | --- |
| `fonts/NotoSerifJP-Regular.otf` | Noto Serif JP 2.003, [`Serif/SubsetOTF/JP/NotoSerifJP-Regular.otf`](https://github.com/notofonts/noto-cjk/blob/Serif2.003/Serif/SubsetOTF/JP/NotoSerifJP-Regular.otf) of the tag `Serif2.003` of noto-cjk, without changes. SHA-256: `2c9a12dbd4f2408c4610c7ee84a108b62d7236c3775baed618c64d9cb44b2f04` | [SIL Open Font License 1.1](src/main/assets/fonts/NotoSerifJP-LICENSE.txt) |
| `characters/jisx0213.tsv` | The EUC-JIS-2004 table of [Project X0213](http://x0213.org/codetable/), `euc-jis-2004-std.txt`. Copyright (C) 2001 earthian@tama.or.jp, (C) 2001 I'O, (C) 2006, 2009 Project X0213 | "You can use, modify, distribute this table freely." |
| `characters/accents.tsv` | [`yml/accent_table.yml`](https://github.com/aozorahack/aozora2html/blob/master/yml/accent_table.yml) of aozora2html | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) |

This builds the tables, and needs Python 3:

```sh
python tables.py euc-jis-2004-std.txt accent_table.yml
```
