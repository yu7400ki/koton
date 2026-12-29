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
    pub size: Length,
    /// The factors `[a, b, c, d, e, f]` that move a point `(x, y)` of the outline to
    /// `(a * x + c * y + e, b * x + d * y + f)`.
    pub transform: [Length; 6],
}

impl Glyph {
    pub fn new(id: u32, size: f32, transform: [f32; 6]) -> Self {
        Self {
            id,
            size: Length::new(size),
            transform: transform.map(Length::new),
        }
    }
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
    pub page: usize,
    /// The start and the end of the characters across the line.
    pub across: [Length; 2],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measures {
    pub width: Length,
    pub height: Length,
    pub annotation_band: Length,
    /// The extent of a line with its annotation band.
    pub line_extent: Length,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub measures: Measures,
    /// The glyphs of a surface are on one page.
    pub pages: Vec<Page>,
    pub lines: Vec<Line>,
}

impl Snapshot {
    /// Describes the first difference between two layouts.
    pub fn difference(&self, other: &Self) -> Option<String> {
        if self.measures != other.measures {
            return Some(format!("{:?} and {:?}", self.measures, other.measures));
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
        None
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
    let changes: [(&str, Change); 20] = [
        ("glyph id", |s| {
            kind_with(s, 1)?[0].id += 1;
            Some(())
        }),
        ("glyph x", |s| {
            let glyph = kind_with(s, 1)?.last_mut()?;
            glyph.transform[4] = glyph.transform[4].next();
            Some(())
        }),
        ("glyph y", |s| {
            let glyph = kind_with(s, 1)?.last_mut()?;
            glyph.transform[5] = glyph.transform[5].next();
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
        ("page of a line", |s| {
            s.lines.last_mut()?.page += 1;
            Some(())
        }),
        ("start of a line across it", |s| {
            let line = s.lines.last_mut()?;
            line.across[0] = line.across[0].next();
            Some(())
        }),
        ("end of a line across it", |s| {
            let line = s.lines.last_mut()?;
            line.across[1] = line.across[1].next();
            Some(())
        }),
        ("glyph size", |s| {
            let glyph = kind_with(s, 1)?.last_mut()?;
            glyph.size = glyph.size.next();
            Some(())
        }),
        ("glyph turn", |s| {
            let glyph = kind_with(s, 1)?.last_mut()?;
            glyph.transform[1] = glyph.transform[1].next();
            Some(())
        }),
        ("page width", |s| {
            s.measures.width = s.measures.width.next();
            Some(())
        }),
        ("page height", |s| {
            s.measures.height = s.measures.height.next();
            Some(())
        }),
        ("annotation band", |s| {
            s.measures.annotation_band = s.measures.annotation_band.next();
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
