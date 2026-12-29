//! Requirements on the fonts of the tests.

use std::collections::HashSet;

use read_fonts::types::{NameId, Tag};
use read_fonts::{FontRef, TableProvider};

use crate::fixtures::fonts;

fn gsub_feature_tags(font: &FontRef<'_>) -> HashSet<Tag> {
    font.gsub()
        .expect("GSUB table")
        .feature_list()
        .expect("GSUB feature list")
        .feature_records()
        .iter()
        .map(|record| record.feature_tag())
        .collect()
}

#[test]
fn test_fonts_support_vertical_text_and_ofl_license() {
    for (name, font) in fonts() {
        let font = FontRef::from_index(font.data(), font.index()).expect("a font");

        assert!(font.vmtx().is_ok(), "{name} lacks vmtx");
        assert!(font.vorg().is_ok(), "{name} lacks VORG");
        assert!(font.vhea().is_ok(), "{name} lacks vhea");

        let features = gsub_feature_tags(&font);
        for tag in [b"vert", b"vrt2", b"hwid", b"liga"].map(Tag::new) {
            assert!(features.contains(&tag), "{name} lacks GSUB feature {tag}");
        }

        let names = font.name().expect("name table");
        let texts = |id: NameId| -> Vec<String> {
            names
                .name_record()
                .iter()
                .filter(|record| record.name_id() == id)
                .filter_map(|record| record.string(names.string_data()).ok())
                .map(|text| text.to_string())
                .collect()
        };
        assert!(
            texts(NameId::LICENSE_DESCRIPTION)
                .iter()
                .any(|text| text.contains("SIL Open Font License") && text.contains("Version 1.1")),
            "{name} does not declare the SIL Open Font License 1.1"
        );
        for id in [
            NameId::FAMILY_NAME,
            NameId::UNIQUE_ID,
            NameId::FULL_NAME,
            NameId::POSTSCRIPT_NAME,
        ] {
            let texts = texts(id);
            assert!(!texts.is_empty(), "{name} lacks name {id}");
            for text in texts {
                assert!(text.starts_with("Koton"), "{name} is named {text}");
            }
        }
    }

    let license = include_str!("../../../../fixtures/fonts/OFL.txt");
    assert!(license.contains("SIL OPEN FONT LICENSE Version 1.1"));
}
