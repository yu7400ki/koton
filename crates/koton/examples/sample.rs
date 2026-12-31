//! Writes two facing pages of vertical text as an SVG image: a heading, ruby, emphasis marks, numbers in
//! one em, turned Latin letters, an illustration, and a note.
//!
//! ```text
//! cargo run --example sample -- <font file> > sample.svg
//! ```

mod svg;

use koton::{
    Document, Font, Frame, Image, Layout, LayoutOptions, NotePlacement, Paragraph, ParagraphFormat,
    Size, WritingMode,
};
use svg::Svg;

/// The space around the text of a page.
const MARGIN: f32 = 32.0;

/// The illustration: a moon over two mountains.
const MOUNTAINS: &str = "\
<symbol id=\"mountains\" viewBox=\"0 0 160 120\">
<rect width=\"160\" height=\"120\" fill=\"#dfe6ea\"/>
<circle cx=\"118\" cy=\"30\" r=\"11\" fill=\"#fbf8ef\"/>
<path d=\"M0 92L46 44L66 64L82 50L160 104V120H0Z\" fill=\"#93a7b3\"/>
<path d=\"M46 44L31 60L42 57L49 63L57 55Z\" fill=\"#fbf8ef\"/>
<path d=\"M0 112L52 88L104 108L160 90V120H0Z\" fill=\"#4d6472\"/>
</symbol>
";

fn document() -> Document {
    let mut document = Document::new();
    let heading = ParagraphFormat::new()
        .with_scale(1.4)
        .with_line_span(3)
        .with_indent(2.0);
    let title = Paragraph::new()
        .text("一　")
        .ruby("峠", "とうげ")
        .text("の茶屋");
    document.push(title.with_heading(1).with_format(heading));

    let note = document.push_note(Paragraph::from(
        "（１）　米と麹から作る、甘くて温かい飲み物。",
    ));
    document.push(
        Paragraph::new()
            .text("　茶屋に着いたのは、12月24日の午後3時だった。雪はもう止んで、")
            .ruby("稜線", "りょうせん")
            .text("の上に薄い月が出ている。"),
    );
    document.push(Paragraph::from("「お客さん、汽車はもう出ましたよ」"));
    document.push(
        Paragraph::new()
            .text("　")
            .ruby("主人", "あるじ")
            .text("は、")
            .ruby_parts([("囲", "い"), ("炉", "ろ"), ("裏", "り")])
            .text("に")
            .ruby("炭", "すみ")
            .text("を足しながら言った。次の汽車は、明日の朝の7時10分だという。急ぐ旅でもない。わたしは、")
            .emphasis("一晩だけ")
            .text("泊めてもらうことにした。窓の外は、もう暗くなっている。"),
    );
    document.push(Paragraph::from("「どうぞ、ゆっくりしていって」"));
    let size = Size {
        width: 160.0,
        height: 120.0,
    };
    document.push(Image::new("mountains", Some(size)));
    document.push(
        Paragraph::new()
            .text("　")
            .ruby("甘酒", "あまざけ")
            .note_mark("（１）", note)
            .text("の湯気の向こうの")
            .ruby("暦", "こよみ")
            .text("には、赤い字でMerry Christmasと書いてある。熱い湯呑みを、両手で包んだ。"),
    );
    document.push(Paragraph::from(
        "　山の夜は静かだ。遠くで汽笛が鳴った――明日は、きっと晴れる。",
    ));
    document
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("the font file is missing")?;
    let font = Font::from_data(std::fs::read(path)?, 0)?;
    let options = LayoutOptions::new(18.0).with_note_placement(NotePlacement::PageEnd);
    let frame = Frame::grid(WritingMode::VerticalRl, 17, 13);
    let layout = Layout::new(&document(), &font, &options, frame)?;
    if let Some(missing) = layout.missing_characters().first() {
        return Err(format!("the font has no {}", missing.character).into());
    }

    let size = layout.page_size();
    let (page_width, height) = (size.width + 2.0 * MARGIN, size.height + 2.0 * MARGIN);
    let width = page_width * layout.page_count() as f32;
    println!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\">\n\
         {MOUNTAINS}<rect width=\"{width}\" height=\"{height}\" rx=\"6\" fill=\"#fdfcf8\"/>"
    );
    let mut svg = Svg::new(&layout).ok_or("the font has no outlines")?;
    // The first page of vertical text is at the right.
    for page in layout.pages() {
        let left = width - page_width * (page.index() + 1) as f32;
        svg.elements.clear();
        page.draw(&mut svg);
        println!(
            "<g transform=\"translate({} {MARGIN})\">\n{}</g>",
            left + MARGIN,
            svg.elements
        );
        if page.index() > 0 {
            println!(
                "<path d=\"M{0} 0V{height}\" stroke=\"#e4e0d5\"/>",
                left + page_width
            );
        }
    }
    println!("</svg>");
    Ok(())
}
