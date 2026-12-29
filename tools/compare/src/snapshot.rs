//! A form of a layout that both implementations produce.

/// A position in the text. `offset` counts bytes of UTF-8.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub paragraph: usize,
    pub offset: usize,
}

/// A length. Two lengths are equal when all their bits are.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Length(u32);

impl Length {
    pub fn new(value: f32) -> Self {
        Self(value.to_bits())
    }

    pub fn value(self) -> f32 {
        f32::from_bits(self.0)
    }

    /// Returns the next longer length.
    pub fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

impl std::fmt::Debug for Length {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} ({:#010x})", f32::from_bits(self.0), self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glyph {
    pub id: u32,
    pub x: Length,
    pub y: Length,
}

/// What the glyphs of a group are and how they stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Body,
    SidewaysBody,
    Ruby,
    SidewaysRuby,
    Emphasis,
    SidewaysEmphasis,
}

impl Kind {
    pub const ALL: [Self; 6] = [
        Self::Body,
        Self::SidewaysBody,
        Self::Ruby,
        Self::SidewaysRuby,
        Self::Emphasis,
        Self::SidewaysEmphasis,
    ];
}

/// The glyphs of each [`Kind`], in the order of the layout.
pub type Glyphs = [Vec<Glyph>; Kind::ALL.len()];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub start: Position,
    pub glyphs: Glyphs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub start: Position,
    /// The number of glyphs of each [`Kind`].
    pub counts: [usize; Kind::ALL.len()],
}

/// The measures of a surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Surface {
    pub height: Length,
    pub annotation_band: Length,
    /// The extent of a line with its annotation band.
    pub line_extent: Length,
    /// The start of the annotation band of each line.
    pub tops: Vec<Length>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// The size of the glyphs of the body and that of the annotations.
    pub sizes: [Length; 2],
    /// The glyphs of a surface are on one page.
    pub pages: Vec<Page>,
    pub lines: Vec<Line>,
    pub surface: Option<Surface>,
}

impl Snapshot {
    /// Describes the first difference between two layouts.
    pub fn difference(&self, other: &Self) -> Option<String> {
        if self.sizes != other.sizes {
            return Some(format!("sizes: {:?} and {:?}", self.sizes, other.sizes));
        }
        if let Some(difference) = first_difference("line", &self.lines, &other.lines) {
            return Some(difference);
        }
        for (index, (a, b)) in self.pages.iter().zip(&other.pages).enumerate() {
            if a.start != b.start {
                return Some(format!(
                    "the start of page {index}: {:?} and {:?}",
                    a.start, b.start
                ));
            }
            for (kind, (a, b)) in Kind::ALL.iter().zip(a.glyphs.iter().zip(&b.glyphs)) {
                if let Some(difference) = first_difference("glyph", a, b) {
                    return Some(format!("page {index}, {kind:?}, {difference}"));
                }
            }
        }
        if self.pages.len() != other.pages.len() {
            return Some(format!(
                "{} and {} pages",
                self.pages.len(),
                other.pages.len()
            ));
        }
        (self.surface != other.surface)
            .then(|| format!("surface: {:?} and {:?}", self.surface, other.surface))
    }
}

fn first_difference<T: PartialEq + std::fmt::Debug>(
    name: &str,
    a: &[T],
    b: &[T],
) -> Option<String> {
    if a == b {
        return None;
    }
    let index = a.iter().zip(b).take_while(|(a, b)| a == b).count();
    Some(format!(
        "{name} {index} of {} and {}: {:?} and {:?}",
        a.len(),
        b.len(),
        a.get(index),
        b.get(index)
    ))
}

/// Checks that [`Snapshot::difference`] reports a change of each part of `snapshot`.
/// Returns the names of the changes that it was possible to make.
pub fn check_changes(snapshot: &Snapshot) -> Result<Vec<&'static str>, String> {
    /// Makes the change unless `snapshot` lacks the part.
    type Change = fn(&mut Snapshot) -> Option<()>;

    fn kind_with(snapshot: &mut Snapshot, count: usize) -> Option<&mut Vec<Glyph>> {
        let glyphs = snapshot.pages.iter_mut().flat_map(|page| &mut page.glyphs);
        glyphs.into_iter().find(|glyphs| glyphs.len() >= count)
    }
    let changes: [(&str, Change); 14] = [
        ("glyph id", |s| {
            kind_with(s, 1)?[0].id += 1;
            Some(())
        }),
        ("glyph x", |s| {
            let glyph = kind_with(s, 1)?.last_mut()?;
            glyph.x = glyph.x.next();
            Some(())
        }),
        ("glyph y", |s| {
            let glyph = kind_with(s, 1)?.last_mut()?;
            glyph.y = glyph.y.next();
            Some(())
        }),
        ("glyph order", |s| {
            let mut glyphs = s.pages.iter_mut().flat_map(|page| &mut page.glyphs);
            // Two equal glyphs have no order.
            glyphs.find_map(|glyphs| {
                let index = glyphs.windows(2).position(|pair| pair[0] != pair[1])?;
                glyphs.swap(index, index + 1);
                Some(())
            })
        }),
        ("missing glyph", |s| kind_with(s, 1)?.pop().map(|_| ())),
        ("orientation", |s| {
            let page = s.pages.iter_mut().find(|page| !page.glyphs[0].is_empty())?;
            let glyph = page.glyphs[0].pop()?;
            page.glyphs[1].push(glyph);
            Some(())
        }),
        ("role", |s| {
            let page = s.pages.iter_mut().find(|page| !page.glyphs[2].is_empty())?;
            let glyph = page.glyphs[2].pop()?;
            page.glyphs[4].push(glyph);
            Some(())
        }),
        ("page start", |s| {
            s.pages.last_mut()?.start.offset += 1;
            Some(())
        }),
        ("page count", |s| s.pages.pop().map(|_| ())),
        ("line start", |s| {
            s.lines.last_mut()?.start.offset += 1;
            Some(())
        }),
        ("line count", |s| s.lines.pop().map(|_| ())),
        ("glyphs of a line", |s| {
            s.lines.last_mut()?.counts[0] += 1;
            Some(())
        }),
        ("font size", |s| {
            s.sizes[1] = s.sizes[1].next();
            Some(())
        }),
        ("surface height", |s| {
            let surface = s.surface.as_mut()?;
            surface.height = surface.height.next();
            Some(())
        }),
    ];
    let mut made = Vec::new();
    for (name, change) in changes {
        let mut changed = snapshot.clone();
        if change(&mut changed).is_none() {
            continue;
        }
        if snapshot.difference(&changed).is_none() || changed.difference(snapshot).is_none() {
            return Err(format!("a change of the {name} is not reported"));
        }
        made.push(name);
    }
    Ok(made)
}
