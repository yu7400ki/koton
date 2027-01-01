//! Which font of a set draws each character, how large the character is, and where it stands.

use koton::{
    Block, Decoration, Document, Emphasis, Font, FontSet, Frame, GlyphOrientation, Layout,
    LayoutError, LayoutOptions, Note, Paragraph, ParagraphFormat, Point, Role, ShapeKind,
    TextOrientation, TextPosition, WritingMode,
};

use crate::fixtures::{minimal_font, serif};
use crate::random::Random;
use crate::support::*;
use WritingMode::{HorizontalTb, VerticalRl};

/// A set of three fonts: `H` is 0.7, 0.6, and 0.5 high in them, and the baseline is 0.38, 0.25, and 0.3
/// from the center of the line.
fn fonts() -> FontSet {
    FontSet::new(minimal_font("capitals.ttf"))
        .with_latin(minimal_font("latin.ttf"))
        .with_fallback(minimal_font("symbols.ttf"))
}

const BODY: usize = 0;
const LATIN: usize = 1;
const FALLBACK: usize = 2;
const NAMED: usize = 3;

/// A glyph with its size and its place in ems.
#[derive(Debug)]
struct Drawn {
    text: String,
    font: usize,
    size: f32,
    is_sideways: bool,
    /// The place of the origin from the start of the line.
    along: f32,
    /// The place of the origin from the center of the line: downward in a horizontal line, and to the
    /// right in a vertical one.
    across: f32,
}

fn lay_out_with(fonts: &FontSet, paragraph: Paragraph, mode: WritingMode) -> Layout {
    let document = Document::from_iter([paragraph.into()]);
    Layout::new(&document, fonts, &options(), Frame::grid(mode, 40, 5)).expect("a layout")
}

/// Returns the glyphs of the first line with `role` in their order along the line.
fn drawn(layout: &Layout, role: Role) -> Vec<Drawn> {
    let line = layout.line(0).expect("a line").rect();
    let runs = layout.glyph_runs().filter(|run| run.role() == role);
    let mut drawn: Vec<Drawn> = runs
        .flat_map(|run| {
            run.glyphs().map(move |glyph| {
                let origin = glyph.origin();
                let (along, across) = match layout.frame().writing_mode() {
                    HorizontalTb => (origin.x, origin.y - (line.top + line.bottom) / 2.0),
                    VerticalRl => (origin.y, origin.x - (line.left + line.right) / 2.0),
                };
                Drawn {
                    text: glyph.text().unwrap_or_default().to_owned(),
                    font: run.font_index(),
                    size: run.size() / EM,
                    is_sideways: run.orientation() == GlyphOrientation::Sideways,
                    along: along / EM,
                    across: across / EM,
                }
            })
        })
        .collect();
    drawn.sort_by(|a, b| a.along.total_cmp(&b.along));
    drawn
}

/// Returns the font of each character of `text` in one line.
fn fonts_of(fonts: &FontSet, paragraph: Paragraph, mode: WritingMode) -> Vec<usize> {
    let layout = lay_out_with(fonts, paragraph, mode);
    let glyphs = drawn(&layout, Role::Body);
    glyphs.iter().map(|glyph| glyph.font).collect()
}

#[test]
fn a_character_is_in_the_first_font_with_a_glyph() {
    for (text, expected) in [
        ("山A「A」…", vec![BODY, LATIN, BODY, LATIN, BODY, BODY]),
        ("海♪", vec![FALLBACK, FALLBACK]),
        // The Latin font lacks `é`, and the letters beside it are in the same font.
        ("AéA", vec![BODY; 3]),
        ("Aé A", vec![BODY, BODY, LATIN, LATIN]),
        ("Aé山A", vec![BODY, BODY, BODY, LATIN]),
        ("(é)", vec![BODY; 3]),
        // The symbol of a unit does not change the font of its number.
        ("5㎏", vec![LATIN, FALLBACK]),
        ("AA㎏", vec![LATIN, LATIN, FALLBACK]),
        // No font has a glyph for `ж`.
        ("Aж", vec![LATIN, BODY]),
        // An invisible character needs no glyph.
        ("A\u{200D}A", vec![LATIN; 3]),
        ("A\u{200D}é", vec![BODY; 3]),
        ("海\u{E0100}", vec![FALLBACK]),
        // The font with a glyph for the first character draws the mark with it.
        ("海\u{3099}", vec![FALLBACK, FALLBACK]),
        ("AAé", vec![BODY; 3]),
    ] {
        for mode in [HorizontalTb, VerticalRl] {
            assert_eq!(fonts_of(&fonts(), text.into(), mode), expected, "{text}");
        }
    }
    // The fallback has both the number and the symbol of its unit.
    let fonts = FontSet::new(minimal_font("capitals.ttf"))
        .with_latin(minimal_font("latin.ttf"))
        .with_fallback(serif());
    assert!(serif().has_glyph('5') && serif().has_glyph('㎏'));
    for mode in MODES {
        assert_eq!(fonts_of(&fonts, "5㎏".into(), mode), [LATIN, FALLBACK]);
    }
}

#[test]
fn a_dash_beside_western_characters_is_in_the_font_for_them() {
    let fonts = FontSet::new(minimal_font("complete.ttf"))
        .with_latin(serif())
        .with_latin_scale(1.5);
    let (body, latin) = ((BODY, 1.0), (LATIN, 1.5));
    for dash in ["—", "―", "─"] {
        for (text, expected) in [
            ("A—A", vec![latin; 3]),
            ("1—2", vec![latin; 3]),
            ("A—山", vec![latin, latin, body]),
            ("山—A", vec![body, latin, latin]),
            ("e\u{301}—山", vec![latin, latin, body]),
            // No Western character is beside it.
            ("山—山", vec![body; 3]),
            ("A 山—山", vec![latin, latin, body, body, body]),
        ] {
            let text = text.replace('—', dash);
            for mode in MODES {
                for role in [Role::Body, Role::Ruby] {
                    let paragraph = match role {
                        Role::Body => text.as_str().into(),
                        _ => Paragraph::new().ruby("山山山山山", &text),
                    };
                    let glyphs = drawn(&lay_out_with(&fonts, paragraph, mode), role);
                    let em = if role == Role::Body { 1.0 } else { 0.5 };
                    let drawn = glyphs.iter().filter(|glyph| glyph.text != "\u{301}");
                    let drawn: Vec<_> = drawn.map(|glyph| (glyph.font, glyph.size / em)).collect();
                    assert_eq!(drawn, expected, "{text} in {mode:?} as {role:?}");
                }
            }
        }
    }
    // The body has all characters of the word.
    let fonts = FontSet::new(serif()).with_latin(minimal_font("no-dash-characters.ttf"));
    for mode in MODES {
        assert_eq!(fonts_of(&fonts, "A—A".into(), mode), [BODY; 3]);
        assert_eq!(fonts_of(&fonts, "A山A".into(), mode), [LATIN, BODY, LATIN]);
    }
}

#[test]
fn two_characters_in_one_em_have_one_font_when_one_has_both() {
    let body = || FontSet::new(minimal_font("capitals.ttf"));
    let digits = |fonts: &FontSet, text: &str| fonts_of(fonts, text.into(), VerticalRl);
    assert_eq!(digits(&fonts(), "山12山"), [BODY, LATIN, LATIN, BODY]);
    assert_eq!(digits(&fonts(), "!?"), [BODY, BODY]);
    // Neither font has both characters.
    let marks = |first: &str, second: &str| {
        FontSet::new(minimal_font(first)).with_fallback(minimal_font(second))
    };
    assert_eq!(
        digits(&marks("no-question.ttf", "no-exclamation.ttf"), "!?"),
        [0, 1]
    );
    assert_eq!(
        digits(&marks("no-question.ttf", "capitals.ttf"), "!?"),
        [1, 1]
    );
    assert_eq!(digits(&body(), "!?"), [0, 0]);
}

#[test]
fn the_fonts_of_a_name_are_before_the_others() {
    let named = |name: &str| Decoration::new().with_font(name);
    let fonts = fonts()
        .with_named("symbols", minimal_font("symbols.ttf"))
        .with_named(
            "latin",
            FontSet::new(minimal_font("symbols.ttf")).with_latin(minimal_font("latin.ttf")),
        );
    let text = "海山Aé";
    let paragraph = |decoration| Paragraph::new().decorated(text, decoration);
    let format = || ParagraphFormat::new().with_font("symbols");
    for (paragraph, expected) in [
        (paragraph(Decoration::new()), [FALLBACK, BODY, BODY, BODY]),
        // The body has both letters, and is after the fonts of the name.
        (paragraph(named("symbols")), [NAMED, BODY, BODY, BODY]),
        (paragraph(named("latin")), [NAMED + 1, BODY, BODY, BODY]),
        (
            Paragraph::from(text).with_format(format()),
            [NAMED, BODY, BODY, BODY],
        ),
        // The name of a run is before that of the paragraph.
        (
            paragraph(named("latin")).with_format(format()),
            [NAMED + 1, BODY, BODY, BODY],
        ),
    ] {
        for mode in MODES {
            assert_eq!(fonts_of(&fonts, paragraph.clone(), mode), expected);
        }
    }
    let letter = |name| Paragraph::new().decorated("A", named(name));
    assert_eq!(fonts_of(&fonts, letter("symbols"), HorizontalTb), [LATIN]);
    assert_eq!(fonts_of(&fonts, letter("latin"), HorizontalTb), [NAMED + 2]);
}

#[test]
fn two_characters_have_the_size_of_the_font_without_a_glyph_for_their_mark() {
    // No font has a glyph for the mark.
    let sizes = |fonts: &FontSet, text: &str| -> Vec<f32> {
        let glyphs = drawn(&lay_out_with(fonts, text.into(), VerticalRl), Role::Body);
        glyphs.iter().map(|glyph| glyph.size).collect()
    };
    for fonts in [
        FontSet::new(minimal_font("cff.otf")),
        FontSet::new(minimal_font("cff.otf")).with_fallback(minimal_font("symbols.ttf")),
    ] {
        assert_eq!(sizes(&fonts, "11\u{711}"), [1.0; 3]);
    }
}

#[test]
fn two_digits_of_one_em_keep_their_size() {
    // The two digits are 1.12 ems wide at the size of 1.
    let scale = 1.0 / 1.12;
    let fonts = fonts().with_latin_scale(scale);
    for font_size in (1..400).map(|quarters| quarters as f32 / 4.0) {
        let document = Document::from_iter([Paragraph::from("12").into()]);
        let options = LayoutOptions::new(font_size);
        let frame = Frame::grid(VerticalRl, 9, 5);
        let layout = Layout::new(&document, &fonts, &options, frame).expect("a layout");
        let sizes: Vec<f32> = layout.glyph_runs().map(|run| run.size()).collect();
        assert_eq!(sizes, [scale * font_size]);
    }
}

#[test]
fn two_digits_shrink_to_one_em() {
    // A digit of the Latin font is 0.4 ems wide, and its widest pair `??` is 0.9 ems wide. The font has
    // no `2`, which is 0.56 ems wide in the body. The body has no `1`.
    let fonts = |scale| {
        FontSet::new(minimal_font("no-digit-one.ttf"))
            .with_latin(minimal_font("narrow-digits.ttf"))
            .with_latin_scale(scale)
    };
    for (scale, text, expected) in [
        (1.2, "11", [(LATIN, 1.2); 2]),
        (2.0, "11", [(LATIN, 1.0 / 0.9); 2]),
        (1.0, "12", [(LATIN, 1.0), (BODY, 1.0)]),
        (2.0, "12", [(LATIN, 2.0 / 1.36), (BODY, 1.0 / 1.36)]),
    ] {
        let layout = lay_out_with(&fonts(scale), text.into(), VerticalRl);
        let mut glyphs = drawn(&layout, Role::Body);
        glyphs.sort_by(|a, b| a.across.total_cmp(&b.across));
        let is_equal = |(glyph, expected): (&Drawn, &(usize, f32))| {
            glyph.font == expected.0 && is_near(glyph.size, expected.1)
        };
        assert!(
            glyphs.len() == 2 && glyphs.iter().zip(&expected).all(is_equal),
            "{glyphs:?} are not {expected:?}"
        );
    }
}

#[test]
fn an_upright_digit_of_the_latin_font_has_its_latin_form() {
    let digits = minimal_font("narrow-digits.ttf");
    let glyphs = |fonts: &FontSet, text: &str, mode| -> Vec<u32> {
        let layout = lay_out_with(fonts, text.into(), mode);
        let runs = layout.glyph_runs().filter(|run| run.font().has_glyph('3'));
        let glyphs = runs.flat_map(|run| run.glyphs().map(|glyph| glyph.id()));
        glyphs.collect()
    };
    let latin = FontSet::new(minimal_font("symbols.ttf")).with_latin(digits.clone());
    let body = FontSet::new(digits);
    let form = |text, mode| glyphs(&body, text, mode)[0];
    let (latin_form, japanese_form) = (form("3", HorizontalTb), form("0", HorizontalTb));
    assert_ne!(latin_form, japanese_form);
    for (text, count) in [("海3海", 1), ("海33海", 2), ("海333海", 3)] {
        assert_eq!(glyphs(&latin, text, HorizontalTb), vec![latin_form; count]);
        assert_eq!(glyphs(&latin, text, VerticalRl), vec![latin_form; count]);
        let text = text.trim_matches('海');
        assert_eq!(glyphs(&body, text, VerticalRl), vec![japanese_form; count]);
        // Ruby has the same forms.
        let layout = |fonts| {
            let paragraph = Paragraph::new().ruby("海海", text);
            lay_out_with(fonts, paragraph, VerticalRl)
        };
        for (fonts, form) in [(&latin, latin_form), (&body, japanese_form)] {
            let layout = layout(fonts);
            let ruby = layout.glyph_runs().filter(|run| run.role() == Role::Ruby);
            let ruby: Vec<u32> = ruby
                .flat_map(|run| run.glyphs().map(|glyph| glyph.id()))
                .collect();
            assert_eq!(ruby, vec![form; count]);
        }
    }
}

/// Checks the size of each glyph, and its place along and across the line.
fn assert_glyphs(layout: &Layout, role: Role, expected: &[(&str, f32, f32, f32)]) {
    let actual = drawn(layout, role);
    let is_equal = |(a, b): (&Drawn, &(&str, f32, f32, f32))| {
        let is_same = |a: f32, b: f32| (a - b).abs() < 0.001;
        a.text == b.0 && is_same(a.size, b.1) && is_same(a.along, b.2) && is_same(a.across, b.3)
    };
    assert!(
        actual.len() == expected.len() && actual.iter().zip(expected).all(is_equal),
        "{:?}: {actual:?} are not {expected:?}",
        layout.frame().writing_mode()
    );
}

/// The size at which `H` of the Latin font is as high as that of the body.
const LATIN_SIZE: f32 = 0.7 / 0.6;

#[test]
fn capitals_are_as_high_as_those_of_the_body_and_on_its_baseline() {
    let text = "山A海♪5㎏";
    let layout = lay_out_with(&fonts(), text.into(), HorizontalTb);
    let (letter, digit) = (0.64 * LATIN_SIZE, 0.56 * LATIN_SIZE);
    // A quarter of an em is beside the letter. The symbols of the fallback are on the same baseline,
    // and its ideograph is in the center of the line.
    let after_letter = 1.25 + letter + 0.25;
    let number = after_letter + 2.0;
    assert_glyphs(
        &layout,
        Role::Body,
        &[
            ("山", 1.0, 0.0, 0.38),
            ("A", LATIN_SIZE, 1.25, 0.38),
            ("海", 1.0, after_letter, 0.3),
            ("♪", 1.0, after_letter + 1.0, 0.38),
            ("5", LATIN_SIZE, number, 0.38),
            ("㎏", 1.0, number + digit, 0.38),
        ],
    );
}

#[test]
fn characters_of_a_vertical_line_are_on_the_baseline_of_the_body() {
    let layout = |text: &str| lay_out_with(&fonts(), text.into(), VerticalRl);
    // The turned letters.
    let letter = 0.64 * LATIN_SIZE;
    assert_glyphs(
        &layout("Aaa"),
        Role::Body,
        &[
            ("A", LATIN_SIZE, 0.0, -0.38),
            ("a", LATIN_SIZE, letter, -0.38),
            ("a", LATIN_SIZE, letter + 0.4 * LATIN_SIZE, -0.38),
        ],
    );
    // The upright ones have one em each, whose baseline is 0.88 from its start.
    let digit = 0.56 * LATIN_SIZE;
    assert_glyphs(
        &layout("山A海♪5山"),
        Role::Body,
        &[
            ("山", 1.0, 0.88, -0.5),
            ("A", LATIN_SIZE, 1.88, -letter / 2.0),
            ("海", 1.0, 2.88, -0.5),
            ("♪", 1.0, 3.88, -0.5),
            ("5", LATIN_SIZE, 4.88, -digit / 2.0),
            ("山", 1.0, 5.88, -0.5),
        ],
    );
    // Two digits are 1.12 ems wide at the size of 1, and become one em wide.
    let size = 1.0 / 1.12;
    let baseline = 0.5 + 0.38 * size / LATIN_SIZE;
    assert_glyphs(
        &layout("12"),
        Role::Body,
        &[("1", size, baseline, -0.5), ("2", size, baseline, 0.0)],
    );
}

#[test]
fn the_size_of_western_letters_follows_the_body_of_the_set() {
    let size_and_baseline = |fonts: &FontSet, decoration: Decoration, text: &str| {
        let paragraph = Paragraph::new().decorated(text, decoration);
        let glyphs = drawn(&lay_out_with(fonts, paragraph, HorizontalTb), Role::Body);
        (glyphs[0].size, glyphs[0].across)
    };
    let set =
        |body: &str, latin: &str| FontSet::new(minimal_font(body)).with_latin(minimal_font(latin));
    let named = |fonts: FontSet| fonts.with_named("symbols", minimal_font("symbols.ttf"));
    let of_name = || Decoration::new().with_font("symbols");
    let plain = Decoration::new;
    for (fonts, decoration, text, expected) in [
        (fonts(), plain(), "A", (LATIN_SIZE, 0.38)),
        (fonts().with_latin_scale(2.0), plain(), "A", (2.0, 0.38)),
        // The scale is not for the other fonts.
        (fonts().with_latin_scale(2.0), plain(), "é", (1.0, 0.38)),
        // The ratio of the heights is 1.4, and 0.71.
        (
            set("capitals.ttf", "symbols.ttf"),
            plain(),
            "é",
            (1.25, 0.38),
        ),
        (set("symbols.ttf", "capitals.ttf"), plain(), "A", (0.8, 0.3)),
        // One of the fonts has no `H`.
        (set("complete.ttf", "latin.ttf"), plain(), "A", (1.0, 0.38)),
        (
            set("capitals.ttf", "complete.ttf"),
            plain(),
            "A",
            (1.0, 0.38),
        ),
        // The fonts without a name draw the letter beside the body of the name.
        (named(fonts()), of_name(), "A", (0.5 / 0.6, 0.3)),
        (named(fonts()), of_name(), "é", (1.0, 0.3)),
        (
            named(fonts().with_latin_scale(2.0)),
            of_name(),
            "A",
            (2.0, 0.3),
        ),
    ] {
        let actual = size_and_baseline(&fonts, decoration, text);
        assert!(
            is_near(actual.0, expected.0) && is_near(actual.1, expected.1),
            "{text}: {actual:?} is not {expected:?}"
        );
    }
}

#[test]
fn a_part_of_a_named_paragraph_can_have_the_fonts_without_a_name() {
    let fonts = fonts().with_named("symbols", minimal_font("symbols.ttf"));
    let unnamed = || Decoration::new().with_font(FontSet::UNNAMED);
    let named =
        |paragraph: Paragraph| paragraph.with_format(ParagraphFormat::new().with_font("symbols"));
    let part = Paragraph::new()
        .text("海")
        .decorated("海A", unnamed())
        .text("海");
    for (paragraph, expected) in [
        (named(part.clone()), [NAMED, FALLBACK, LATIN, NAMED]),
        (part, [FALLBACK, FALLBACK, LATIN, FALLBACK]),
        (
            Paragraph::from("海海A海")
                .with_format(ParagraphFormat::new().with_font(FontSet::UNNAMED)),
            [FALLBACK, FALLBACK, LATIN, FALLBACK],
        ),
    ] {
        for mode in MODES {
            assert_eq!(fonts_of(&fonts, paragraph.clone(), mode), expected);
        }
    }
    let with_ruby = Paragraph::new()
        .ruby("山", "海")
        .decorated("山", unnamed().with_ruby("海"));
    for mode in MODES {
        let layout = lay_out_with(&fonts, named(with_ruby.clone()), mode);
        let ruby = drawn(&layout, Role::Ruby);
        let fonts: Vec<_> = ruby.iter().map(|glyph| glyph.font).collect();
        assert_eq!(fonts, [NAMED, FALLBACK]);
    }
}

#[test]
fn warichu_and_notes_of_a_named_paragraph_can_have_the_fonts_without_a_name() {
    let fonts = fonts().with_named("symbols", minimal_font("symbols.ttf"));
    let unnamed = || Decoration::new().with_font(FontSet::UNNAMED);
    let named = || ParagraphFormat::new().with_font("symbols");
    let part = |decoration: Decoration| {
        let mut of_paragraph = decoration.clone();
        of_paragraph.font = None;
        Paragraph::new()
            .decorated("海", of_paragraph.clone())
            .decorated("海A", decoration)
            .decorated("海", of_paragraph)
            .with_format(named())
    };
    for mode in MODES {
        let fonts_of = |layout: &Layout| -> Vec<(String, usize)> {
            let mut found = Vec::new();
            for run in layout.glyph_runs() {
                let glyphs = run.glyphs();
                found.extend(glyphs.map(|glyph| {
                    let text = glyph.text().unwrap_or_default().to_owned();
                    (text, run.font_index())
                }));
            }
            found.sort();
            found
        };
        let glyph = |text: &str, font| (text.to_owned(), font);
        let expected = [
            glyph("A", LATIN),
            glyph("海", FALLBACK),
            glyph("海", NAMED),
            glyph("海", NAMED),
        ];
        let warichu = lay_out_with(&fonts, part(unnamed().with_warichu()), mode);
        assert_eq!(fonts_of(&warichu), expected);

        let mut document = Document::new();
        let note = document.push_note(part(unnamed()));
        let frame = Frame::grid(mode, 10, 5);
        let layout = Layout::of_note(&document, note, &fonts, &options(), frame);
        assert_eq!(fonts_of(&layout.expect("a layout")), expected);
    }
}

/// Returns `document` with the font `of_format` for each paragraph with text, and with the first font of
/// `of_runs` and the second one in turn for its runs.
fn with_font_names(
    document: &Document,
    of_format: Option<&str>,
    of_runs: [Option<&str>; 2],
) -> Document {
    let rename = |block: &Block| -> Block {
        let Block::Paragraph(paragraph) = block else {
            return block.clone();
        };
        let mut format = paragraph.format().clone();
        format.font = of_format.map(Into::into);
        let mut names = of_runs.into_iter().cycle();
        let renamed = with_decorations(paragraph, |copy, text, mut decoration| {
            // The runs around one without characters have different fonts.
            if !text.is_empty() {
                decoration.font = names.next().flatten().map(Into::into);
            }
            copy.decorated(text, decoration)
        });
        renamed.with_format(format).into()
    };
    let mut renamed = Document::from_iter(document.blocks().iter().map(rename));
    for note in document.notes() {
        renamed.push_note(Note::from_iter(note.blocks().iter().map(rename)));
    }
    renamed
}

#[test]
fn the_fonts_without_a_name_are_the_same_in_a_named_paragraph_and_in_another_one() {
    let fonts = FontSet::new(minimal_font("complete.ttf"))
        .with_latin(serif())
        .with_named(
            "other",
            FontSet::new(serif()).with_latin(minimal_font("latin.ttf")),
        );
    // The numbers of those in rubies, in notes, and in the texts of documents with warichu.
    let mut runs_without_name = [0; 3];
    for seed in 0..400 {
        let mut random = Random::new(seed);
        let options = random.options();
        let size = options.font_size();
        let document = match seed % 3 {
            0 => random.document_with_notes(size),
            1 => random.document_with_warichu(size),
            _ => random.document(size),
        };
        let of_paragraph =
            with_font_names(&document, Some("other"), [Some(FontSet::UNNAMED), None]);
        let of_runs = with_font_names(&document, None, [None, Some("other")]);
        for frame in random.frames(size) {
            let layout = |document: &Document| {
                Layout::new(document, &fonts, &options, frame).expect("a layout")
            };
            let (of_paragraph, of_runs) = (layout(&of_paragraph), layout(&of_runs));
            let (a, b) = (glyphs_of_lines(&of_paragraph), glyphs_of_lines(&of_runs));
            assert_eq!(a, b, "{seed}, {frame:?}");
            let rects = |layout: &Layout| -> Vec<_> {
                let lines = layout
                    .lines()
                    .map(|line| (line.page(), line.range(), line.rect()));
                lines.collect()
            };
            assert_eq!(rects(&of_paragraph), rects(&of_runs), "{seed}, {frame:?}");
            let without_name = of_paragraph.glyph_runs().filter(|run| run.font_index() < 2);
            for run in without_name {
                let of_note = of_paragraph
                    .line(run.lines().start)
                    .is_some_and(|line| line.note().is_some());
                let kinds = [
                    run.role() == Role::Ruby,
                    of_note,
                    seed % 3 == 1 && run.role() == Role::Body,
                ];
                for (count, is_kind) in runs_without_name.iter_mut().zip(kinds) {
                    *count += usize::from(is_kind);
                }
            }
        }
    }
    assert!(
        runs_without_name.iter().all(|&count| count > 500),
        "{runs_without_name:?}"
    );
}

#[test]
fn fonts_cannot_have_the_name_of_those_without_one() {
    let document = Document::from_iter([Paragraph::from("山").into()]);
    let layout = |fonts: FontSet| {
        let frame = Frame::grid(HorizontalTb, 10, 5);
        Layout::new(&document, fonts, &options(), frame).err()
    };
    let unnamed = || fonts().with_named(FontSet::UNNAMED, serif());
    assert_eq!(layout(unnamed()), Some(LayoutError::EmptyFontName));
    // The names of a set with a name have no effect.
    assert_eq!(layout(fonts().with_named("other", unnamed())), None);
}

#[test]
fn ruby_is_in_the_fonts_of_its_base_and_marks_are_in_the_body() {
    let fonts = fonts().with_named("symbols", minimal_font("symbols.ttf"));
    let decoration = |ruby: &str| {
        Decoration::new()
            .with_ruby(ruby)
            .with_emphasis(Emphasis::Standard)
    };
    for (decoration, expected) in [
        (decoration("海A"), [FALLBACK, LATIN]),
        (decoration("海A").with_font("symbols"), [NAMED, LATIN]),
    ] {
        for mode in MODES {
            let paragraph = Paragraph::new().decorated("山山", decoration.clone());
            let layout = lay_out_with(&fonts, paragraph, mode);
            let fonts_of = |role| -> Vec<usize> {
                let glyphs = drawn(&layout, role);
                glyphs.iter().map(|glyph| glyph.font).collect()
            };
            assert_eq!(fonts_of(Role::Ruby), expected);
            assert_eq!(fonts_of(Role::Emphasis), [BODY, BODY]);
        }
    }
}

#[test]
fn a_dash_is_in_the_font_of_the_body_of_its_set() {
    let fonts = FontSet::new(minimal_font("symbols.ttf"))
        .with_fallback(minimal_font("complete.ttf"))
        .with_named("complete", minimal_font("complete.ttf"));
    for mode in MODES {
        // The body lacks the glyph, and the font after it is not for dashes.
        let layout = lay_out_with(&fonts, "――".into(), mode);
        assert!(drawn(&layout, Role::Body).is_empty());
        let named = Decoration::new().with_font("complete");
        let paragraph = Paragraph::new()
            .text("――")
            .decorated("――", named)
            .text("――");
        let layout = lay_out_with(&fonts, paragraph, mode);
        let glyphs = drawn(&layout, Role::Body);
        assert_eq!(
            glyphs.iter().map(|glyph| glyph.font).collect::<Vec<_>>(),
            [2]
        );
        let line = layout.line(0).expect("a line").rect();
        let center = across(&layout, line);
        let shapes: Vec<_> = layout.shapes().collect();
        assert_eq!(shapes.len(), 2);
        for (shape, start) in shapes.iter().zip([0.0, 4.0]) {
            assert_eq!(shape.kind, ShapeKind::Rectangle);
            assert!(is_near(along(shape.rect, mode).0 / EM, start));
            assert!(is_near(along(shape.rect, mode).1 / EM, start + 2.0));
            let sides = across(&layout, shape.rect);
            assert!(is_near(sides.0 + sides.1, center.0 + center.1), "{mode:?}");
        }
        // The line of the glyph is 0.38 above its baseline, as the center of its own font is.
        let expected = match mode {
            HorizontalTb => 0.38,
            VerticalRl => -0.38,
        };
        assert!(is_near(glyphs[0].across, expected), "{:?}", glyphs[0]);
        // A rectangle of a named set is in the center of the line as well.
        let reversed = FontSet::new(minimal_font("complete.ttf"))
            .with_named("symbols", minimal_font("symbols.ttf"));
        let named = Decoration::new().with_font("symbols");
        let layout = lay_out_with(&reversed, Paragraph::new().decorated("――", named), mode);
        let shape = layout.shapes().next().expect("a rectangle");
        let (sides, center) = (
            across(&layout, shape.rect),
            across(&layout, layout.line(0).expect("a line").rect()),
        );
        assert!(is_near(sides.0 + sides.1, center.0 + center.1), "{mode:?}");
    }
}

#[test]
fn a_line_for_a_dash_is_as_thick_as_in_the_body_of_its_set() {
    let thickness = |fonts: &FontSet, decoration: Decoration| {
        MODES.map(|mode| {
            let paragraph = Paragraph::new().decorated("――", decoration.clone());
            let layout = lay_out_with(fonts, paragraph, mode);
            let shape = layout.shapes().next().expect("a rectangle");
            let (start, end) = across(&layout, shape.rect);
            (end - start) / EM
        })
    };
    let [plain, other] = ["symbols.ttf", "only-em-dash.ttf"].map(minimal_font);
    let alone =
        [&plain, &other].map(|font| thickness(&FontSet::new(font.clone()), Decoration::new()));
    assert!(
        alone[0]
            .iter()
            .zip(alone[1])
            .all(|(&a, b)| (a - b).abs() > 0.005)
    );
    let fonts = FontSet::new(plain).with_named("other", other);
    let of_name = thickness(&fonts, Decoration::new().with_font("other"));
    assert!(
        of_name
            .iter()
            .zip(alone[1])
            .all(|(&a, b)| (a - b).abs() < 0.001)
    );
}

#[test]
fn a_font_without_vertical_forms_affects_only_its_own_characters() {
    let fonts = FontSet::new(minimal_font("complete.ttf"))
        .with_named("turned", minimal_font("no-vertical-forms.ttf"));
    let paragraph = Paragraph::new()
        .text("ー")
        .decorated("ー", Decoration::new().with_font("turned"));
    let glyphs = drawn(&lay_out_with(&fonts, paragraph, VerticalRl), Role::Body);
    let is_sideways: Vec<bool> = glyphs.iter().map(|glyph| glyph.is_sideways).collect();
    assert_eq!(is_sideways, [false, true]);
    // The body does not have the character.
    let fonts = FontSet::new(minimal_font("symbols.ttf"));
    for (fallback, is_sideways) in [("complete.ttf", false), ("no-vertical-forms.ttf", true)] {
        let fonts = fonts.clone().with_fallback(minimal_font(fallback));
        let glyphs = drawn(&lay_out_with(&fonts, "ー".into(), VerticalRl), Role::Body);
        assert_eq!(glyphs[0].is_sideways, is_sideways);
    }
}

#[test]
fn only_characters_that_no_font_has_are_missing() {
    for mode in MODES {
        let paragraph = Paragraph::from("海ж漢")
            .ruby("海", "ж海")
            .text("山\u{3099}");
        let layout = lay_out_with(&fonts(), paragraph, mode);
        let missing: Vec<(char, usize)> = layout
            .missing_characters()
            .iter()
            .map(|missing| (missing.character, missing.position.offset))
            .collect();
        assert_eq!(missing, [('ж', 3), ('漢', 5), ('ж', 8), ('\u{3099}', 14)]);
    }
    // The body draws the mark with its letter, and another font has only the mark.
    let fonts = FontSet::new(minimal_font("symbols.ttf"));
    assert!(serif().has_glyph('\u{3099}') && !serif().has_glyph('ש'));
    for (fonts, count) in [(fonts.clone(), 2), (fonts.with_fallback(serif()), 1)] {
        for mode in MODES {
            let layout = lay_out_with(&fonts, "ש\u{3099}".into(), mode);
            assert_eq!(layout.missing_characters().len(), count);
        }
    }
}

#[test]
fn a_layout_has_all_fonts_of_its_set() {
    let fonts = |names: &[&str]| {
        let mut fonts = fonts();
        for name in names {
            let set = FontSet::new(minimal_font(name));
            let latin = minimal_font("no-bar.ttf");
            fonts = fonts.with_named(name, set.with_latin(latin).with_named("other", serif()));
        }
        fonts
    };
    let data = |fonts: &[Font]| -> Vec<Vec<u8>> {
        fonts.iter().map(|font| font.data().to_vec()).collect()
    };
    let set = fonts(&["wide-digits.ttf", "no-dash.ttf", "wide-digits.ttf"]);
    let layout = lay_out_with(&set, "山".into(), HorizontalTb);
    let expected = [
        "capitals.ttf",
        "latin.ttf",
        "symbols.ttf",
        "no-dash.ttf",
        "no-bar.ttf",
        "wide-digits.ttf",
        "no-bar.ttf",
    ];
    assert_eq!(data(layout.fonts()), data(&expected.map(minimal_font)));

    let named = set.named("no-dash.ttf").expect("the fonts of the name");
    assert_eq!(named.body().data(), minimal_font("no-dash.ttf").data());
    assert!(named.latin().is_some() && named.latin_scale().is_none());
    assert!(named.named("other").is_none() && set.named("other").is_none());
    assert_eq!(set.fallbacks().len(), 1);
    assert_eq!(set.with_latin_scale(1.1).latin_scale(), Some(1.1));
}

#[test]
fn a_name_that_the_fonts_do_not_have_is_an_error() {
    let fonts = fonts().with_named("known", serif());
    let error = |paragraph: Paragraph| {
        let document = Document::from_iter([body().into(), paragraph.into()]);
        let frame = Frame::grid(HorizontalTb, 10, 5);
        Layout::new(&document, &fonts, &options(), frame).err()
    };
    let unknown = |offset, name: &str| {
        Some(LayoutError::UnknownFontName {
            position: TextPosition::new(1, offset),
            name: name.into(),
        })
    };
    let named = |name: &str| Decoration::new().with_font(name);
    let paragraph = || Paragraph::from("山").decorated("川", named("known"));
    assert_eq!(error(paragraph()), None);
    let last = paragraph().decorated("川", named("other"));
    assert_eq!(error(last.clone()), unknown(6, "other"));
    let of_format = |name| ParagraphFormat::new().with_font(name);
    assert_eq!(
        error(last.clone().with_format(of_format("known"))),
        unknown(6, "other")
    );
    assert_eq!(
        error(last.clone().with_format(of_format("Known"))),
        unknown(0, "Known")
    );

    // The first error in the text is returned.
    let invalid = |paragraph: Paragraph| paragraph.decorated("川", scale(0.0));
    assert_eq!(error(invalid(last)), unknown(6, "other"));
    let first = invalid(paragraph()).decorated("川", named("other"));
    let expected = LayoutError::InvalidDocument {
        position: TextPosition::new(1, 6),
        name: "scale",
        value: 0.0,
    };
    assert_eq!(error(first), Some(expected.clone()));
    // A text has both errors.
    let both = paragraph().decorated("川", named("other").with_scale(0.0));
    assert_eq!(error(both), Some(expected));
    let message = unknown(6, "other").expect("an error").to_string();
    assert_eq!(
        message,
        "the font \"other\" at byte 6 of block 1 is unknown"
    );
}

#[test]
fn the_scale_of_a_latin_font_is_a_positive_number() {
    let layout = |fonts: FontSet| {
        let document = Document::from_iter([body().into()]);
        Layout::new(
            &document,
            fonts,
            &options(),
            Frame::grid(HorizontalTb, 10, 5),
        )
        .err()
    };
    for value in [0.0, -1.0, f32::INFINITY] {
        let invalid = || fonts().with_latin_scale(value);
        let name = "latin_scale";
        let expected = Some(LayoutError::InvalidOption { name, value });
        assert_eq!(layout(invalid()), expected);
        assert_eq!(layout(fonts().with_named("other", invalid())), expected);
    }
    assert!(matches!(
        layout(fonts().with_latin_scale(f32::NAN)),
        Some(LayoutError::InvalidOption { .. })
    ));
}

#[test]
fn a_latin_font_has_finite_positions_or_is_too_large() {
    let scales = [1e-38, 1.0, 1e6, 1e12, 1e20, 1e24, 1e30, f32::MAX];
    let text = "A 12 AAé、A—A".repeat(30);
    for font_size in [0.1, EM, 1e6] {
        let results = scales.map(|scale| {
            let fonts = fonts().with_latin_scale(scale);
            let document = Document::from_iter([Paragraph::from(text.as_str()).into()]);
            let options = LayoutOptions::new(font_size);
            MODES.map(|mode| {
                let frame = Frame::grid(mode, 10, 5);
                let layout = match Layout::new(&document, &fonts, &options, frame) {
                    Ok(layout) => layout,
                    Err(error) => {
                        let name = "latin_scale";
                        let value = scale;
                        assert_eq!(error, LayoutError::InvalidOption { name, value });
                        return false;
                    }
                };
                for run in layout.glyph_runs() {
                    for glyph in run.glyphs() {
                        let origin = glyph.origin();
                        let numbers = [origin.x, origin.y, run.size()];
                        assert!(numbers.iter().all(|number| number.is_finite()), "{glyph:?}");
                    }
                }
                true
            })
        });
        assert_eq!(results[..3], [[true; 2]; 3], "{font_size}");
        assert_eq!(results[7], [false; 2], "{font_size}");
    }
}

/// Returns whether `character` needs its own glyph. Another dash or a line can stand in for a dash.
fn needs_glyph(character: char) -> bool {
    let is_dash = matches!(character, '―' | '—' | '─');
    let is_space = character.is_whitespace() || character.is_control();
    let is_invisible = matches!(character,
        '\u{AD}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}'
        | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}' | '\u{E0000}'..='\u{E0FFF}');
    !is_dash && !is_space && !is_invisible
}

/// Returns the line, the number in the font, the size, and the origin of each glyph in the order of
/// these.
fn glyphs_of_lines(layout: &Layout) -> Vec<(usize, u32, f32, f32, f32)> {
    let mut glyphs = Vec::new();
    for run in layout.glyph_runs() {
        for line in run.lines() {
            let of_line = run.glyphs_of_line(line);
            for glyph in run.glyphs().skip(of_line.start).take(of_line.len()) {
                let origin = glyph.origin();
                glyphs.push((line, glyph.id(), run.size(), origin.x, origin.y));
            }
        }
    }
    glyphs.sort_by(|a, b| {
        let ids = (a.0, a.1).cmp(&(b.0, b.1));
        let sizes = ids.then(a.2.total_cmp(&b.2));
        sizes.then(a.3.total_cmp(&b.3)).then(a.4.total_cmp(&b.4))
    });
    glyphs
}

#[test]
fn a_set_of_equal_fonts_is_like_one_font() {
    let alone = FontSet::new(serif());
    let set = FontSet::new(serif())
        .with_latin(serif())
        .with_fallback(serif())
        .with_named("same", FontSet::new(serif()).with_latin(serif()));
    let options = LayoutOptions::new(EM);
    for seed in 0..300 {
        let document = Random::new(seed).document(EM);
        let layout = |fonts: &FontSet| {
            let frame = Frame::grid(HorizontalTb, 5 + (seed % 9) as u32, 7);
            Layout::new(&document, fonts, &options, frame).expect("a layout")
        };
        let (alone, set) = (layout(&alone), layout(&set));
        let ranges = |layout: &Layout| -> Vec<_> {
            let lines = layout.lines().map(|line| (line.page(), line.range()));
            lines.collect()
        };
        assert_eq!(ranges(&alone), ranges(&set), "{seed}");
        let (alone_glyphs, set_glyphs) = (glyphs_of_lines(&alone), glyphs_of_lines(&set));
        assert_eq!(alone_glyphs.len(), set_glyphs.len(), "{seed}");
        for (a, b) in alone_glyphs.iter().zip(&set_glyphs) {
            let is_same = is_near(a.2, b.2) && is_near(a.3, b.3) && is_near(a.4, b.4);
            assert!(
                (a.0, a.1) == (b.0, b.1) && is_same,
                "{seed}: {a:?} is not {b:?}"
            );
        }
        assert_eq!(
            alone.missing_characters(),
            set.missing_characters(),
            "{seed}"
        );
    }
}

#[test]
fn a_font_without_the_glyph_draws_only_what_the_others_lack() {
    let names = ["capitals.ttf", "latin.ttf", "symbols.ttf", "no-bar.ttf"];
    let options = LayoutOptions::new(EM);
    for seed in 0..200 {
        let mut random = Random::new(seed);
        let mut font = || match random.below(6) {
            4 => serif(),
            index => minimal_font(names[index % names.len()]),
        };
        let unnamed = FontSet::new(font()).with_latin(font());
        let named = FontSet::new(font()).with_fallback(font());
        let fonts = unnamed.with_named("other", named);
        let blocks = random.document(EM).blocks().to_vec();
        let document = Document::from_iter(blocks.into_iter().map(|block| match block {
            Block::Paragraph(paragraph) => {
                let mut is_named = false;
                let decorate = |mut decoration: Decoration| {
                    // The characters in one em have other glyphs than those of the text.
                    if decoration.orientation == Some(TextOrientation::Combined) {
                        decoration.orientation = None;
                    }
                    is_named = !is_named;
                    if is_named {
                        decoration.with_font("other")
                    } else {
                        decoration
                    }
                };
                rebuilt(&paragraph, decorate).into()
            }
            block => block,
        }));
        for mode in MODES {
            let frame = Frame::grid(mode, 11, 7);
            let layout = Layout::new(&document, &fonts, &options, frame).expect("a layout");
            let missing: Vec<char> = layout
                .missing_characters()
                .iter()
                .map(|missing| missing.character)
                .collect();
            for character in &missing {
                let unnamed = &layout.fonts()[..2];
                assert!(!unnamed.iter().any(|font| font.has_glyph(*character)));
            }
            for run in layout.glyph_runs() {
                for text in run.glyphs().filter_map(|glyph| glyph.text()) {
                    // A glyph can stand for a letter with its accent when the font lacks the letter.
                    let mut characters = text.chars();
                    let (Some(character), None) = (characters.next(), characters.next()) else {
                        continue;
                    };
                    assert!(
                        run.font().has_glyph(character)
                            || missing.contains(&character)
                            || !needs_glyph(character),
                        "{seed}: {text:?} in {}",
                        run.font_index()
                    );
                }
            }
        }
    }
}

/// Returns the role, the font size, the glyph, the place, and the text of each glyph.
fn glyphs_of(layout: &Layout) -> Vec<(Role, f32, u32, Point, Option<String>)> {
    let mut glyphs = Vec::new();
    for run in layout.glyph_runs() {
        glyphs.extend(run.glyphs().map(|glyph| {
            let text = glyph.text().map(str::to_owned);
            (run.role(), run.size(), glyph.id(), glyph.origin(), text)
        }));
    }
    glyphs
}

#[test]
fn other_fonts_do_not_change_the_lines_of_the_body() {
    let [_, (_, sans)] = crate::fixtures::fonts();
    // The lines of the second font are taller than those of the body.
    let others = [sans, minimal_font("tall-line.ttf")];
    let alone = FontSet::new(serif());
    let with_others = others.each_ref().map(|other| {
        let with_latin = alone.clone().with_latin(other.clone());
        let with_both = with_latin.clone().with_fallback(other.clone());
        let with_fallback = alone.clone().with_fallback(other.clone());
        [
            (with_latin, false),
            (with_both, false),
            (with_fallback, true),
        ]
    });
    let with_others = with_others.concat();
    let mut random = Random::new(902);
    let (mut same_lines, mut same_glyphs) = (0, 0);
    for _ in 0..100 {
        let options = random.options();
        let japanese = Document::from_iter([
            random.japanese_paragraph().into(),
            random.japanese_paragraph().into(),
        ]);
        let any = random.document(options.font_size());
        let frames = random.frames(options.font_size());
        for (index, frame) in frames.into_iter().enumerate() {
            let lay_out = |document: &Document, fonts: &FontSet| {
                Layout::new(document, fonts, &options, frame).expect("a layout")
            };
            let any_alone = lay_out(&any, &alone);
            let japanese_alone = lay_out(&japanese, &alone);
            for (others, has_only_fallback) in &with_others {
                let layout = lay_out(&any, others);
                assert_eq!(layout.metrics(), any_alone.metrics());
                // The last frame is a surface that is as long as its lines.
                if index < 2 {
                    assert_eq!(layout.page_size(), any_alone.page_size());
                }
                if *has_only_fallback && any_alone.missing_characters().is_empty() {
                    assert_eq!(
                        glyphs_of(&layout),
                        glyphs_of(&any_alone),
                        "{any:?} {frame:?}"
                    );
                    same_glyphs += 1;
                }
                if japanese_alone.missing_characters().is_empty() {
                    let layout = lay_out(&japanese, others);
                    let lines = |layout: &Layout| -> Vec<_> {
                        let lines = layout.lines();
                        lines.map(|line| (line.page(), line.range())).collect()
                    };
                    assert_eq!(
                        lines(&layout),
                        lines(&japanese_alone),
                        "{japanese:?} {frame:?}"
                    );
                    same_lines += 1;
                }
            }
        }
    }
    assert!(
        same_lines > 200 && same_glyphs > 50,
        "{same_lines} {same_glyphs}"
    );
}
