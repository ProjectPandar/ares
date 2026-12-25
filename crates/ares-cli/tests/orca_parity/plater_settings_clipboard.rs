//! Process settings and height ranges pasted in the object list
//! (`docs/architecture/2026-12-25-object-settings-clipboard.md`). Native slices the project with
//! the pasted values written by hand.

use std::io::{Cursor, Write};

use ares_core::{ConfigOverrides, PlaterSession, SettingsClipboard};
use zip::{ZipWriter, write::SimpleFileOptions};

use super::super::plater_archive::rewrite_archive;
use super::assert_oracle_like_native;
use crate::runner::repo_root;

/// One object of a solid and a modifier with 2 walls, 15% infill and 5 top and 3 bottom layers.
const MODIFIER: &str = "tests/parity/planar-cut/split-nonmodel-modifier.3mf";

type Settings<'a> = &'a [(&'a str, &'a str)];

/// `MODIFIER` with settings for the object, the solid and the modifier.
fn project(settings: [Settings; 3]) -> Vec<u8> {
    let input = std::fs::read(repo_root().join(MODIFIER)).unwrap();
    rewrite_archive(&input, |name, text| {
        (name == "Metadata/model_settings.config").then(|| {
            let elements = ["<object ", "<part id=\"1\"", "<part id=\"2\""];
            elements
                .iter()
                .zip(settings)
                .fold(text.to_owned(), |mut text, (element, settings)| {
                    let start = text.find(element).unwrap();
                    let end = start + text[start..].find('>').unwrap() + 1;
                    let metadata = settings
                        .iter()
                        .map(|(key, value)| format!(r#"<metadata key="{key}" value="{value}"/>"#));
                    text.insert_str(end, &metadata.collect::<String>());
                    text
                })
        })
    })
}

/// `MODIFIER` with height ranges as `(limits, options)`.
fn ranged(ranges: &[([f64; 2], Settings)]) -> Vec<u8> {
    let mut archive = ZipWriter::new_append(Cursor::new(project([&[]; 3]))).unwrap();
    archive
        .start_file(
            "Metadata/layer_config_ranges.xml",
            SimpleFileOptions::default(),
        )
        .unwrap();
    write!(archive, "<objects><object id=\"1\">").unwrap();
    for ([min, max], options) in ranges {
        write!(archive, "<range min_z=\"{min}\" max_z=\"{max}\">").unwrap();
        for (key, value) in *options {
            write!(archive, "<option opt_key=\"{key}\">{value}</option>").unwrap();
        }
        write!(archive, "</range>").unwrap();
    }
    write!(archive, "</object></objects>").unwrap();
    archive.finish().unwrap().into_inner()
}

/// The live session and the reloaded file against Native on `oracle`.
fn assert_like_native(label: &str, session: &PlaterSession, oracle: Vec<u8>) {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native(label, session, oracle.clone(), 1);
    let reloaded = PlaterSession::load(saved).unwrap();
    assert_oracle_like_native(label, &reloaded, oracle, 1);
}

fn pasted(
    (source, copied): ([Settings; 3], Option<usize>),
    target: [Settings; 3],
    rows: &[(usize, Option<usize>)],
) -> PlaterSession {
    let mut clipboard = SettingsClipboard::default();
    PlaterSession::load(project(source))
        .unwrap()
        .copy_settings(0, copied, &mut clipboard)
        .unwrap();
    let mut session = PlaterSession::load(project(target)).unwrap();
    session
        .paste_settings(rows, &clipboard, &ConfigOverrides::default())
        .unwrap();
    session
}

#[test]
fn settings_pasted_onto_an_object_slice_like_native() {
    let source: Settings = &[
        ("wall_loops", "4"),
        ("sparse_infill_density", "30%"),
        ("brim_type", "outer_only"),
        ("brim_width", "3"),
    ];
    let session = pasted(
        ([source, &[], &[]], None),
        [
            &[("wall_loops", "3"), ("top_shell_layers", "8")],
            &[],
            &[("sparse_infill_density", "60%")],
        ],
        &[(0, None)],
    );
    let oracle = project([source, &[], &[("sparse_infill_density", "60%")]]);
    assert_like_native("paste-object-settings", &session, oracle);
}

#[test]
fn settings_pasted_onto_parts_slice_like_native() {
    let source: [Settings; 3] = [
        &[("wall_loops", "3"), ("sparse_infill_density", "30%")],
        &[("wall_loops", "5"), ("top_shell_layers", "7")],
        &[],
    ];
    let object: Settings = &[
        ("wall_loops", "4"),
        ("sparse_infill_density", "40%"),
        ("bottom_shell_layers", "6"),
    ];
    let modifier: Settings = &[("wall_loops", "1")];
    let session = pasted(
        (source, Some(0)),
        [object, &[("infill_direction", "10")], modifier],
        &[(0, Some(0))],
    );
    let part: Settings = &[
        ("wall_loops", "5"),
        ("sparse_infill_density", "30%"),
        ("top_shell_layers", "7"),
        ("bottom_shell_layers", "3"),
    ];
    let oracle = project([object, part, modifier]);
    assert_like_native("paste-part-settings", &session, oracle);

    let session = pasted((source, Some(0)), [object, &[], modifier], &[(0, Some(1))]);
    let oracle = project([object, &[], part]);
    assert_like_native("paste-modifier-settings", &session, oracle);
}

/// The first copied range is already there with other settings; the second overlaps one.
#[test]
fn pasted_height_ranges_slice_like_native() {
    let fine: Settings = &[("extruder", "0"), ("layer_height", "0.1")];
    let walls: Settings = &[
        ("extruder", "0"),
        ("layer_height", "0.16"),
        ("wall_loops", "4"),
    ];
    let coarse: Settings = &[("extruder", "0"), ("layer_height", "0.28")];
    let mut clipboard = SettingsClipboard::default();
    PlaterSession::load(ranged(&[([1.0, 2.0], fine), ([4.0, 6.0], coarse)]))
        .unwrap()
        .copy_layer_ranges(0, None, &mut clipboard)
        .unwrap();
    let mut session =
        PlaterSession::load(ranged(&[([1.0, 2.0], walls), ([3.0, 5.0], walls)])).unwrap();
    session.paste_layer_ranges(0, &clipboard).unwrap();
    let oracle = ranged(&[
        ([1.0, 2.0], walls),
        ([3.0, 5.0], walls),
        ([4.0, 6.0], coarse),
    ]);
    assert_like_native("paste-layer-ranges", &session, oracle);
}
