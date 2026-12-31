# Changelog

## 0.1.0

The first version of the crate `koton` and of the libraries for Android, `koton-android`, `koton-pager`, and `koton-compose`.

### Pages

- Pages of vertical or horizontal lines, by their size or by the characters and lines they hold, and one continuous surface of horizontal lines.
- Columns of the same length, with paragraphs, images, and tables across them.
- The line breaking and spacing rules of JLREQ, with punctuation that hangs at the ends of the lines, and two orders of the adjustment of the spaces.
- Up to four threads for the layout of a long document.

### Text

- Ruby for whole words and for the parts of a word, emphasis marks of several kinds, underlines, superscripts, and subscripts.
- Characters of different sizes in one line, and images in the place of characters.
- Upright and turned characters in vertical lines, short numbers in one em, and any characters that a decoration puts side by side in one em.
- Text at the end of the line that other text starts.
- Several fonts for one text, with one for Latin letters and fonts that have a name.

### Blocks

- Paragraphs with indents, alignments, and spaces before and after them.
- Headings that stay with their text, take the place of several lines, or stand at the start of the lines of their text.
- Images with captions.
- Tables whose rows and columns continue on other pages.
- Notes at the ends of the pages, after their paragraphs, after the text, or in two small lines within a line.

### Places in the text

- The page, the line, and the caret of a position, the rectangles of a range, and the character at a point.
- The substitutes for what a font lacks, and the characters without a glyph.

### Android

Three libraries, of which `koton-pager` is for Android 5.0 or later, and the others are for Android 12 or later.

- `koton-android` has the documents and the layout of the crate for Kotlin. The native library is for four ABIs, `arm64-v8a`, `armeabi-v7a`, `x86`, and `x86_64`.
- `koton-android` opens fonts of files, assets, resources, and the system, alone or in sets, and draws the text on a `Canvas`.
- `koton-pager` turns pages in Compose by swipes, taps on zones, and keys, from either side, with a last page for the app. Screen readers have buttons for the turns.
- `koton-compose` has `DocumentReader`, which shows a document in Compose on vertical or horizontal pages, or in horizontal lines that scroll. It keeps the place in the text when the font, the size, or the direction changes.
- `DocumentNote`, `DocumentTable`, and `DocumentSample` show a note, a table, and the first lines of a document alone. A tap on the mark of a note opens the note.
- Text is selected by a long press and two handles, by a mouse, and by the keyboard. The menu copies it, with the cells of tables for spreadsheets, and has the actions of other apps.
- Screen readers read paragraphs and the cells of tables, find headings, open notes, and select text.
- Previews, and tests on the JVM without the native library, show plain text in place of the layout.
