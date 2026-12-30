# Changelog

## Unreleased

### Added

- The crate `koton`, which lays Japanese text out in vertical and horizontal pages and in one continuous horizontal page. It indents and aligns paragraphs, keeps headings with their text, sets characters of different sizes, ruby beside whole words and beside the parts of a word, underlines, and emphasis marks of several kinds, places images with their captions, draws the text with several fonts, and finds the places of characters.
- The library `koton-android` for Android 12 or later, which has the native library for four ABIs.
- The library `koton-compose` for Android 12 or later, which shows a document on pages of vertical or horizontal lines, or as horizontal lines that scroll, in Compose. It keeps the place in the text while the text is laid out again, and screen readers read the text by paragraphs, find its headings, and have a name for a blank page and for an image without a description. `contentLabels` changes these names. `DocumentSample` shows the first lines of a document. In previews, and in tests on the JVM without the native library, plain text stands in for the layout.
