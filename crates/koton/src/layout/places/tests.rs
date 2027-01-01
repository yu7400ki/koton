use super::*;
use crate::options::LayoutOptions;
use crate::typeset::test_support::*;

const MODES: [WritingMode; 2] = [WritingMode::HorizontalTb, WritingMode::VerticalRl];

fn metrics(line_height: f32) -> Metrics {
    let options = LayoutOptions::new(TEST_FONT_SIZE).with_line_height(line_height);
    Metrics::new(test_font(), &options).expect("the metrics")
}

/// The length of the lines.
const LENGTH: f32 = 160.0;

fn places(frame: Frame, metrics: Metrics) -> Places {
    Places::new(frame, metrics, LENGTH)
}

/// Returns the places of pages with five lines of [`TEST_LINE_HEIGHT`].
fn five_places(mode: WritingMode) -> Places {
    places(Frame::grid(mode, 10, 5), metrics(TEST_LINE_HEIGHT))
}

/// Returns how far a line of characters with `metrics` reaches.
fn plain(metrics: &Metrics) -> LineReach {
    LineReach::of_characters(metrics.character_band / 2.0)
}

/// Returns `count` lines of characters with `metrics`.
fn plain_lines(metrics: &Metrics, count: usize) -> impl Iterator<Item = LineToPlace> + Clone {
    let line = LineToPlace {
        reach: plain(metrics),
        is_continued: false,
    };
    std::iter::repeat_n(line, count)
}

/// Takes a place for a line of the body and returns its index on the page.
fn take_line(places: &mut Places) -> usize {
    let metrics = places.metrics;
    (places.take_line(metrics, plain(&metrics)) / metrics.line_height).round() as usize
}

/// Takes places for an image with these extents. Returns the first place, the number of places,
/// and the start and the end across the lines from the side of the first line.
fn take(
    places: &mut Places,
    (along, across): (f32, f32),
    is_last: bool,
) -> (usize, usize, (f32, f32)) {
    let mode = places.frame.writing_mode();
    let size = match mode {
        WritingMode::HorizontalTb => Size {
            width: along,
            height: across,
        },
        WritingMode::VerticalRl => Size {
            width: across,
            height: along,
        },
    };
    take_size(places, Some(size), is_last)
}

fn take_image(places: &mut Places, size: Option<Size>, is_last: bool) -> Rect {
    let figure = Figure {
        size,
        scale: 1.0,
        before: Vec::new(),
        after: Vec::new(),
        is_before_image: false,
        is_last,
    };
    places.place_figure(&figure).image
}

fn take_size(places: &mut Places, size: Option<Size>, is_last: bool) -> (usize, usize, (f32, f32)) {
    let (page_count, taken) = (places.page_count, places.taken);
    let rect = take_image(places, size, is_last);
    let starts_page = places.page_count > page_count;
    let first = if starts_page { 0 } else { taken };
    let mode = places.frame.writing_mode();
    let (start, end) = rect.along(mode);
    assert_eq!(
        start,
        LENGTH - end,
        "the image is in the center of the line"
    );
    let across = rect.across(mode);
    let across = match mode {
        WritingMode::HorizontalTb => across,
        WritingMode::VerticalRl => {
            let width = places.frame.extent_across(&places.metrics, 0.0);
            (width - across.1, width - across.0)
        }
    };
    (first, places.taken - first, across)
}

#[test]
fn an_image_takes_the_least_number_of_places_that_hold_it() {
    for mode in MODES {
        for (extent, count, across) in [
            // The image starts at 16 or after it. The annotations of the next place start at 24, 48, and
            // so on, and its characters start 16 after them.
            (6.0, 1, (18.0, 24.0)),
            (8.0, 1, (16.0, 24.0)),
            (9.0, 2, (35.5, 44.5)),
            (25.0, 2, (23.0, 48.0)),
            (80.0, 4, (16.0, 96.0)),
            // The characters of the last place end at 128.
            (81.0, 5, (31.5, 112.5)),
            (112.0, 5, (16.0, 128.0)),
        ] {
            let mut places = five_places(mode);
            assert_eq!(take(&mut places, (10.0, extent), false), (0, count, across));
        }
    }
}

#[test]
fn an_image_is_between_the_characters_and_the_annotations_beside_it() {
    for mode in MODES {
        // The characters of the first line end at 32.
        for (extent, count, across) in [
            (10.0, 1, (38.0, 48.0)),
            (16.0, 1, (32.0, 48.0)),
            (17.0, 2, (51.5, 68.5)),
        ] {
            let mut places = five_places(mode);
            assert_eq!(take_line(&mut places), 0);
            assert_eq!(take(&mut places, (10.0, extent), false), (1, count, across));
            // The next line is at the place after the image.
            assert_eq!(take_line(&mut places), 1 + count);
        }
        // An image after an image starts at a place.
        let mut places = five_places(mode);
        take(&mut places, (10.0, 8.0), false);
        assert_eq!(take(&mut places, (10.0, 24.0), false), (1, 1, (24.0, 48.0)));
    }
}

#[test]
fn an_image_that_the_rest_of_the_page_does_not_hold_starts_the_next_page() {
    for mode in MODES {
        let mut places = five_places(mode);
        for line in 0..4 {
            assert_eq!(take_line(&mut places), line);
        }
        // From 104 to 128.
        assert_eq!(
            take(&mut places, (10.0, 24.0), false),
            (4, 1, (104.0, 128.0))
        );
        assert_eq!(take_line(&mut places), 0);
        for line in 1..4 {
            assert_eq!(take_line(&mut places), line);
        }
        assert_eq!(take(&mut places, (10.0, 25.0), false), (0, 2, (23.0, 48.0)));
    }
}

#[test]
fn rounding_does_not_add_a_place() {
    for mode in MODES {
        for step in 0..200 {
            // Most of the products of these heights are not exact.
            let line_height = 17.0 + step as f32 * 0.137;
            for starts_with_line in [false, true] {
                for count in 1..8 {
                    let mut places = places(Frame::grid(mode, 10, 9), metrics(line_height));
                    if starts_with_line {
                        take_line(&mut places);
                    }
                    let first = places.taken;
                    let extent = places.region_end(first + count, false) - places.region_start(0.0);
                    assert_eq!(
                        places.places_for(extent, 0.0, false),
                        Some(count),
                        "{line_height}"
                    );
                    let end = places.region_end(first + count, false);
                    let count_for = |errors: f32| {
                        let longer = extent + errors * f32::EPSILON * end;
                        places.places_for(longer, 0.0, false)
                    };
                    assert_eq!(count_for(2.0), Some(count), "{line_height}");
                    assert_eq!(count_for(8.0), Some(count + 1), "{line_height}");
                }
            }
        }
    }
}

#[test]
fn an_image_takes_as_many_places_after_each_line() {
    for mode in MODES {
        for step in 0..200 {
            let line_height = 17.0 + step as f32 * 0.137;
            let mut places = places(Frame::grid(mode, 10, 60), metrics(line_height));
            take_line(&mut places);
            let start = places.region_start(0.0);
            let extents =
                [1, 2, 5].map(|count| (count, places.region_end(1 + count, false) - start));
            for line in 1..50 {
                for (count, extent) in extents {
                    let found = places.places_for(extent, 0.0, false);
                    assert_eq!(found, Some(count), "{line_height}, after {line} lines");
                }
                take_line(&mut places);
            }
        }
    }
}

#[test]
fn a_large_image_is_scaled_down_to_the_page() {
    for mode in MODES {
        for (size, along, count, across) in [
            ((100.0, 224.0), 50.0, 5, (16.0, 128.0)),
            ((320.0, 12.0), 160.0, 1, (18.0, 24.0)),
            ((1600.0, 1120.0), 160.0, 5, (16.0, 128.0)),
            ((1e30, 1.0), 160.0, 1, (24.0, 24.0)),
        ] {
            let mut places = five_places(mode);
            assert_eq!(take(&mut places, size, false), (0, count, across));
            let mut places = five_places(mode);
            let rect = match mode {
                WritingMode::HorizontalTb => (size.0, size.1),
                WritingMode::VerticalRl => (size.1, size.0),
            };
            let size = Size {
                width: rect.0,
                height: rect.1,
            };
            let (start, end) = take_image(&mut places, Some(size), false).along(mode);
            assert_eq!(end - start, along);
        }
    }
}

#[test]
fn an_image_without_a_known_size_fills_a_page_or_a_square() {
    for mode in MODES {
        let mut places = five_places(mode);
        assert_eq!(take_line(&mut places), 0);
        assert_eq!(take_size(&mut places, None, false), (0, 5, (16.0, 128.0)));
    }
    let mut places = places(Frame::continuous(LENGTH), metrics(TEST_LINE_HEIGHT));
    assert_eq!(take_size(&mut places, None, false), (0, 8, (32.0, 192.0)));
}

#[test]
fn a_continuous_surface_ends_with_the_characters_of_its_last_place() {
    let continuous = || places(Frame::continuous(LENGTH), metrics(TEST_LINE_HEIGHT));
    // Up to three times the length of the lines.
    assert_eq!(
        take(&mut continuous(), (320.0, 1200.0), false).2,
        (24.0, 504.0)
    );
    // The surface is 32 high with one place, and 56 with two.
    let mut places = continuous();
    assert_eq!(take(&mut places, (10.0, 16.0), true), (0, 1, (16.0, 32.0)));
    let mut places = continuous();
    assert_eq!(take(&mut places, (10.0, 17.0), true), (0, 2, (27.5, 44.5)));
    let mut places = continuous();
    take_line(&mut places);
    assert_eq!(take(&mut places, (10.0, 24.0), true), (1, 1, (32.0, 56.0)));
    // A page break changes nothing.
    places.end_page();
    assert_eq!(take_line(&mut places), 2);
}

#[test]
fn an_image_does_not_cover_the_line_before_it_in_narrow_spacing() {
    for mode in MODES {
        // The characters of a font can be higher than its em.
        let metrics = Metrics {
            line_height: 10.0,
            ..metrics(TEST_LINE_HEIGHT)
        };
        let mut places = places(Frame::grid(mode, 10, 8), metrics);
        take_line(&mut places);
        // The line ends at 32, and the fifth place starts at 40.
        assert_eq!(take(&mut places, (10.0, 6.0), false), (1, 3, (34.0, 40.0)));
    }
}

#[test]
fn an_image_after_a_space_is_not_in_the_first_annotation_band_in_narrow_spacing() {
    for mode in MODES {
        // The third place starts at 14, in the band that ends at 16.
        let metrics = Metrics {
            line_height: 7.0,
            ..metrics(TEST_LINE_HEIGHT)
        };
        let mut places = places(Frame::grid(mode, 10, 8), metrics);
        take_paragraph(&mut places, 0, 1, 1);
        assert_eq!(take(&mut places, (10.0, 5.0), false), (1, 2, (16.0, 21.0)));
    }
}

#[test]
fn an_image_stays_on_a_page_that_is_smaller_than_a_line() {
    for mode in MODES {
        // The annotation band and the characters of a line have 16 each. The band becomes narrower.
        for (page, start) in [
            (33.0, 16.0),
            (32.0, 16.0),
            (20.0, 4.0),
            (16.0, 0.0),
            (5.0, 0.0),
        ] {
            let frame = Frame::page(mode, page, page);
            let mut places = Places::new(frame, metrics(TEST_LINE_HEIGHT), page);
            let size = Size {
                width: 100.0,
                height: 100.0,
            };
            let rect = take_image(&mut places, Some(size), false);
            let (from, to) = rect.across(mode);
            let across = match mode {
                WritingMode::HorizontalTb => (from, to),
                WritingMode::VerticalRl => (page - to, page - from),
            };
            assert_eq!(across, (start, page.min(32.0)), "{mode:?}");
            assert_eq!(rect.right - rect.left, rect.bottom - rect.top);
        }
    }
}

/// Takes the places of a paragraph of `lines` with the spaces `before` and `after` it. Returns the
/// page and the place of each line.
fn take_paragraph(
    places: &mut Places,
    before: u32,
    lines: usize,
    after: u32,
) -> Vec<(usize, usize)> {
    let format = ParagraphFormat {
        lines_before: before,
        lines_after: after,
        ..ParagraphFormat::default()
    };
    let metrics = places.metrics;
    let lines = places.place_paragraph(&format, metrics, plain_lines(&metrics, lines));
    let place = |line: &LinePlace| (line.page, (line.distance / metrics.line_height) as usize);
    lines.iter().map(place).collect()
}

#[test]
fn a_paragraph_leaves_places_empty_beside_it() {
    for mode in MODES {
        let mut places = five_places(mode);
        // The space before the first paragraph of a page stays.
        assert_eq!(take_paragraph(&mut places, 1, 1, 1), [(0, 1)]);
        // The spaces of two paragraphs add up.
        assert_eq!(take_paragraph(&mut places, 1, 2, 0), [(0, 4), (1, 0)]);
        // The space before a line does not divide.
        assert_eq!(take_paragraph(&mut places, 3, 1, 0), [(1, 4)]);
        assert_eq!(take_paragraph(&mut places, 0, 4, 0)[3], (2, 3));
        assert_eq!(take_paragraph(&mut places, 1, 1, 0), [(3, 1)]);
    }
}

#[test]
fn the_space_after_a_paragraph_ends_with_the_page() {
    for mode in MODES {
        for (lines, after, before, expected) in [
            (3, 1, 0, (0, 4)),
            (3, 2, 0, (1, 0)),
            (3, 9, 0, (1, 0)),
            (5, 1, 0, (1, 0)),
            (3, 9, 2, (1, 2)),
            (3, 1, 1, (1, 1)),
            (2, 1, 1, (0, 4)),
        ] {
            let mut places = five_places(mode);
            take_paragraph(&mut places, 0, lines, after);
            let line = take_paragraph(&mut places, before, 1, 0);
            assert_eq!(line, [expected], "{lines} {after} {before}");
        }
        let mut places = five_places(mode);
        take_paragraph(&mut places, 0, 1, 2);
        places.end_page();
        assert_eq!(take_paragraph(&mut places, 0, 1, 0), [(1, 0)]);
    }
}

#[test]
fn a_page_has_a_place_for_the_line_after_a_long_space() {
    for mode in MODES {
        for before in [4, 5, 100, u32::MAX] {
            let mut places = five_places(mode);
            assert_eq!(take_paragraph(&mut places, before, 1, 0), [(0, 4)]);
            assert_eq!(take_paragraph(&mut places, before, 1, 0), [(1, 4)]);
        }
        let mut places = places(Frame::grid(mode, 10, 1), metrics(TEST_LINE_HEIGHT));
        assert_eq!(
            take_paragraph(&mut places, 1, 2, u32::MAX),
            [(0, 0), (1, 0)]
        );
        assert_eq!(take_paragraph(&mut places, 1, 1, 0), [(2, 0)]);
    }
}

#[test]
fn a_continuous_surface_has_every_space_between_two_lines() {
    let mut places = places(Frame::continuous(LENGTH), metrics(TEST_LINE_HEIGHT));
    assert_eq!(take_paragraph(&mut places, 2, 1, 1), [(0, 2)]);
    places.end_page();
    assert_eq!(take_paragraph(&mut places, 30, 1, 3), [(0, 34)]);
    // The space after the last paragraph does not make the surface longer.
    assert_eq!(places.taken(), 35);
}

#[test]
fn an_image_after_a_space_starts_at_a_place() {
    for mode in MODES {
        let mut places = five_places(mode);
        take_paragraph(&mut places, 0, 1, 1);
        assert_eq!(take(&mut places, (10.0, 24.0), false), (1, 2, (48.0, 72.0)));
        // The space leaves no place for the image.
        take_paragraph(&mut places, 0, 1, 1);
        assert_eq!(take(&mut places, (10.0, 24.0), false), (0, 2, (24.0, 48.0)));
        assert_eq!(places.page(), 1);
    }
}

/// Returns how far random lines reach whose characters have the size of `metrics`, and some larger ones.
fn random_reach(random: &mut Random, metrics: &Metrics) -> LineReach {
    let em = TEST_FONT_SIZE;
    let half = metrics.character_band / 2.0;
    let mut reach = LineReach::of_characters(half);
    let band = |random: &mut Random, extent: f32| [0.0, extent][random.below(2)];
    for size in [half, half * (1.0 + random.below(41) as f32 / 20.0)] {
        let (before, after) = (band(random, size), band(random, 0.1 * em));
        reach.characters = reach.characters.max(size);
        if before > 0.0 {
            reach.annotations = reach.annotations.max(size + before);
        }
        if after > 0.0 {
            reach.underline = reach.underline.max(size + after);
        }
        if size > half {
            (reach.large, reach.large_end) = (size + before, size + after);
        }
    }
    reach
}

/// A line of a random document.
#[derive(Debug, Clone, Copy)]
struct PlacedLine {
    center: f32,
    reach: LineReach,
    /// The heading that it is a part of, or that it stands beside.
    heading: Option<(usize, bool)>,
}

#[test]
fn larger_characters_overlap_no_other_line() {
    let mut random = Random(5);
    let mut counts = [0; 2];
    let heights = [1.0, 1.13, 1.5].map(|ratio| metrics(TEST_LINE_HEIGHT * ratio));
    let options = LayoutOptions::new(TEST_FONT_SIZE * 1.5);
    let large = Metrics::new(test_font(), &options).expect("the metrics");
    for index in 0..10_000 {
        let metrics = heights[random.below(heights.len())];
        let mut places = places(Frame::continuous(LENGTH), metrics);
        let mut placed: Vec<PlacedLine> = Vec::new();
        for block in 0..4 {
            let body = places.metrics;
            let paragraph = |random: &mut Random| {
                let metrics = [body, body, body, body, large][random.below(5)];
                let format = ParagraphFormat {
                    lines_before: [0, 0, 0, 1][random.below(4)],
                    lines_after: [0, 0, 0, 1][random.below(4)],
                    ..ParagraphFormat::default()
                };
                let lines: Vec<LineToPlace> = (0..1 + random.below(2))
                    .map(|_| LineToPlace {
                        reach: random_reach(random, &metrics),
                        is_continued: false,
                    })
                    .collect();
                (format, metrics, lines)
            };
            let mut add =
                |metrics: &Metrics, lines: &[LineToPlace], found: &[LinePlace], heading| {
                    let to_center = body.annotation_band + metrics.character_band / 2.0;
                    placed.extend(lines.iter().zip(found).map(|(line, place)| PlacedLine {
                        center: place.distance + to_center,
                        reach: line.reach,
                        heading,
                    }));
                };
            let (mut format, metrics, lines) = paragraph(&mut random);
            match random.below(3) {
                0 => {
                    format.line_span = Some(1 + random.below(4) as u32);
                    let found = places.place_paragraph(&format, metrics, lines.iter().copied());
                    add(&metrics, &lines, &found, None);
                    counts[0] += 1;
                }
                1 => {
                    let of_heading = || lines.iter().copied();
                    let count = places.count_of_area(2, metrics, of_heading());
                    let (format_beside, of_beside, beside) = paragraph(&mut random);
                    let first = LineBeside {
                        metrics: of_beside,
                        reach: beside[0].reach,
                        spaces_before: format_beside.lines_before as usize,
                    };
                    let count = count.expect("a surface holds every heading");
                    let spaces = format.lines_before as usize;
                    let area = places.start_area(count, spaces, metrics, of_heading(), Some(first));
                    add(&metrics, &lines, &area.heading, Some((block, true)));
                    let of_lines = beside.iter().copied();
                    let found = places.place_paragraph(&format_beside, of_beside, of_lines);
                    let reaches = beside.iter().map(|line| line.reach);
                    let count = places.count_beside(&area, &of_beside, reaches, &found);
                    add(&of_beside, &beside[..count], &found, Some((block, false)));
                    add(&of_beside, &beside[count..], &found[count..], None);
                    if count == beside.len() {
                        places.end_area(&area);
                    }
                    counts[1] += 1;
                }
                _ => {
                    let found = places.place_paragraph(&format, metrics, lines.iter().copied());
                    add(&metrics, &lines, &found, None);
                }
            }
        }
        let tolerance = 2.0 * places.tolerance();
        for (at, before) in placed.iter().enumerate() {
            for after in &placed[at + 1..] {
                let is_beside = match (before.heading, after.heading) {
                    (Some((heading, of_before)), Some((other, of_after))) => {
                        heading == other && of_before != of_after
                    }
                    _ => false,
                };
                let least = least_between_centers(before.reach, after.reach);
                if let Some(least) = least.filter(|_| !is_beside) {
                    let between = after.center - before.center;
                    assert!(
                        between >= least - tolerance,
                        "{index}: {} {before:?} {after:?} {placed:#?}",
                        least - between
                    );
                }
            }
        }
    }
    assert!(counts.iter().all(|&count| count > 5_000), "{counts:?}");
}
