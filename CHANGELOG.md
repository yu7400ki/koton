# Changelog

## 0.1.0

The first version of the crate `koton` and of the library `koton-android`.

### Pages

- Pages of vertical or horizontal lines, by their size or by the characters and lines they hold, and one continuous surface of horizontal lines.
- Columns of the same length, with paragraphs, images, and tables across them.
- The line breaking and spacing rules of JLREQ, with punctuation that hangs at the ends of the lines, and two orders of the adjustment of the spaces.

### Text

- Ruby for whole words and for the parts of a word, emphasis marks of several kinds, underlines, superscripts, and subscripts.
- Characters of different sizes in one line, and images in the place of characters.
- Upright and turned characters in vertical lines, and short numbers in one em.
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

- The library `koton-android` for Android 12 or later, which has the native library for four ABIs.
- Documents of paragraphs with their formats, headings on lines of their own or at the starts of the lines after them, images and tables with captions, page breaks, and notes, which stand at the ends of the pages, after their paragraphs, or after the text.
- Ruby, underlines, emphasis marks, superscripts and subscripts, notes in two small lines within a line, images in the place of characters, and the size, font, and orientation of characters.
- Fonts of files, assets, resources, and the system, alone or in sets.
- The layout of the text, of single blocks, and of single notes in pages, which can have columns with blocks across them, and in one continuous surface.
- The drawing on a `Canvas`, and the places of characters.
- The library `koton-compose` for Android 12 or later, which shows a document on pages of vertical or horizontal lines, or as horizontal lines that scroll, in Compose. `ReaderStyle` puts the notes at the ends of the pages, after their paragraphs, after the text, or nowhere. A tap on or near the mark of a note opens it in a window, which `note` replaces or, with null, leaves out, and `DocumentNote` shows a note alone. `onTableTap` receives the taps on tables, and `DocumentTable` shows a table alone, with its columns as wide as their text. `PageFrame` divides pages into columns. The reader keeps the place in the text while the text is laid out again, and screen readers read the text by paragraphs and the cells of tables, find its headings, open a note and go back to its mark, and have a name for a blank page and for an image without a description. `noteLabels` and `contentLabels` change these names. With a `ReaderSelection`, a long press selects a word, a drag and two handles change the selection by characters, and a finger that rests at an edge brings the next text. A mouse selects by dragging, by a double or triple click, and by a click with Shift, the arrows, Home, and End with Shift change the selection from the keyboard, and screen readers have actions to select paragraphs, copy, and end the selection, which `selectionLabels` names. The menu of the device copies the text, with the cells of tables for spreadsheets, selects all of it, and has the actions of the app and of other apps. `selectionMenu` takes its place. `DocumentSample` shows the first lines of a document. In previews, and in tests on the JVM without the native library, plain text stands in for the layout.
