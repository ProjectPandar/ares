//! `docs/architecture/2026-12-25-object-settings-clipboard.md`: process settings and height ranges
//! copied between rows of the object list (`GUI_ObjectList.cpp:1309-1463`).

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};

use ares_core::{Clipboard, ConfigOverrides, FilamentTarget, PlaterSession, SettingsClipboard};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

/// One object of a solid and a modifier. The preset has 2 walls, 15% infill, 5 top and 3 bottom
/// layers and a brim width of 5.
const MODIFIER: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-nonmodel-modifier.3mf");
const SETTINGS: &str = "Metadata/model_settings.config";
pub(super) const RANGES: &str = "Metadata/layer_config_ranges.xml";

type Options<'a> = &'a [(&'a str, &'a str)];

fn metadata(settings: Options) -> String {
    settings
        .iter()
        .map(|(key, value)| format!(r#"<metadata key="{key}" value="{value}"/>"#))
        .collect()
}

/// `MODIFIER` with settings for the object and each part, and with `ranges` as
/// `(limits, options)`.
pub(super) fn project(
    object: Options,
    parts: [Options; 2],
    ranges: &[([f64; 2], Options)],
) -> PlaterSession {
    let mut source = ZipArchive::new(Cursor::new(MODIFIER)).unwrap();
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut file = source.by_index(index).unwrap();
        if file.name() != SETTINGS {
            archive.raw_copy_file(file).unwrap();
            continue;
        }
        let mut text = String::new();
        file.read_to_string(&mut text).unwrap();
        let text = text.replace(r#"<metadata key="extruder" value="1"/>"#, "");
        let part = |id: usize| text.find(&format!("<part id=\"{id}\"")).unwrap();
        let end = |from: usize| from + text[from..].find('>').unwrap() + 1;
        let ends = [
            end(text.find("<object ").unwrap()),
            end(part(1)),
            end(part(2)),
        ];
        archive
            .start_file(SETTINGS, SimpleFileOptions::default())
            .unwrap();
        write!(
            archive,
            "{}{}{}{}{}{}{}",
            &text[..ends[0]],
            metadata(object),
            &text[ends[0]..ends[1]],
            metadata(parts[0]),
            &text[ends[1]..ends[2]],
            metadata(parts[1]),
            &text[ends[2]..],
        )
        .unwrap();
    }
    if !ranges.is_empty() {
        archive
            .start_file(RANGES, SimpleFileOptions::default())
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
    }
    PlaterSession::load(archive.finish().unwrap().into_inner()).unwrap()
}

pub(super) type Settings = BTreeMap<String, String>;

/// The settings of every object and part in the saved file: `[object, part, part]` for each object.
pub(super) fn saved(session: &PlaterSession) -> Vec<Vec<Settings>> {
    let text = saved_member(session, SETTINGS).unwrap();
    text.split("<object ")
        .skip(1)
        .map(|object| {
            object
                .split("</object>")
                .next()
                .unwrap()
                .split("<part ")
                .map(config)
                .collect()
        })
        .collect()
}

/// The process settings among the metadata of one object or part.
fn config(element: &str) -> Settings {
    let value = |line: &str, name: &str| {
        let start = line.find(name)? + name.len();
        Some(line[start..].split('"').next().unwrap().to_owned())
    };
    element
        .lines()
        .filter_map(|line| Some((value(line, "key=\"")?, value(line, "value=\"")?)))
        .filter(|(key, _)| {
            !["name", "module", "matrix"].contains(&key.as_str()) && !key.starts_with("source_")
        })
        .collect()
}

pub(super) fn saved_member(session: &PlaterSession, name: &str) -> Option<String> {
    let bytes = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut text = String::new();
    archive
        .by_name(name)
        .ok()?
        .read_to_string(&mut text)
        .unwrap();
    Some(text)
}

pub(super) fn settings(entries: &[(&str, &str)]) -> Settings {
    entries
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect()
}

fn copied(session: &PlaterSession, volume: Option<usize>) -> SettingsClipboard {
    let mut clipboard = SettingsClipboard::default();
    session.copy_settings(0, volume, &mut clipboard).unwrap();
    clipboard
}

fn paste(
    session: &mut PlaterSession,
    targets: &[(usize, Option<usize>)],
    clipboard: &SettingsClipboard,
) {
    session
        .paste_settings(targets, clipboard, &ConfigOverrides::default())
        .unwrap();
}

/// Assigns one of three filaments to the first object, or to its part `volume`.
fn set_filament(session: &mut PlaterSession, volume: Option<usize>, slot: i32) {
    let object = &session.project().objects()[0];
    let target = FilamentTarget {
        object: object.id(),
        volume: volume.map(|volume| object.volumes()[volume].id()),
    };
    session.set_filament(&[target], (slot, 3)).unwrap();
}

/// The pasted settings replace the others; the filament stays.
#[test]
fn an_object_takes_the_settings_of_another() {
    let source = project(
        &[("wall_loops", "4"), ("brim_width", "2"), ("extruder", "1")],
        [&[("top_shell_layers", "7")], &[]],
        &[],
    );
    let mut target = project(
        &[("wall_loops", "3"), ("layer_height", "0.3")],
        [&[("bottom_shell_layers", "6")], &[]],
        &[],
    );
    set_filament(&mut target, None, 2);
    paste(&mut target, &[(0, None)], &copied(&source, None));
    assert_eq!(
        saved(&target)[0][..2],
        [
            settings(&[("wall_loops", "4"), ("brim_width", "2"), ("extruder", "2")]),
            settings(&[("bottom_shell_layers", "6")]),
        ]
    );
}

#[test]
fn copied_defaults_reset_the_object() {
    let source = project(&[("extruder", "1")], [&[], &[]], &[]);
    let mut target = project(
        &[
            ("wall_loops", "3"),
            ("enable_support", "1"),
            ("extruder", "1"),
        ],
        [&[], &[]],
        &[],
    );
    let before = target.snapshot();
    paste(&mut target, &[(0, None)], &copied(&source, None));
    assert_eq!(saved(&target)[0][0], settings(&[("extruder", "1")]));

    target.load_snapshot(&before);
    assert_eq!(
        saved(&target)[0][0],
        settings(&[
            ("wall_loops", "3"),
            ("enable_support", "1"),
            ("extruder", "1")
        ])
    );
}

/// The source part prints with 5 walls, 30% infill, 7 top layers and the preset's other values. The
/// target object has the 30% too, but other walls and bottom layers.
fn part_source() -> PlaterSession {
    project(
        &[
            ("wall_loops", "3"),
            ("sparse_infill_density", "30%"),
            ("brim_width", "2"),
            ("extruder", "1"),
        ],
        [
            &[
                ("wall_loops", "5"),
                ("top_shell_layers", "7"),
                ("extruder", "1"),
            ],
            &[],
        ],
        &[],
    )
}

fn part_target() -> PlaterSession {
    let mut session = project(
        &[
            ("wall_loops", "4"),
            ("sparse_infill_density", "30%"),
            ("bottom_shell_layers", "6"),
            ("extruder", "1"),
        ],
        [&[("infill_direction", "10")], &[("infill_direction", "20")]],
        &[],
    );
    set_filament(&mut session, Some(1), 3);
    session
}

/// The first part leaves out the 30% that it inherits, the second holds them (`:1427-1441` runs for
/// the first part only). The object's bottom layers go back to the preset's 3.
#[test]
fn parts_print_like_the_copied_part() {
    let mut target = part_target();
    let object = saved(&target)[0][0].clone();
    paste(
        &mut target,
        &[(0, Some(0)), (0, Some(1))],
        &copied(&part_source(), Some(0)),
    );
    let expected = [
        object,
        settings(&[
            ("bottom_shell_layers", "3"),
            ("top_shell_layers", "7"),
            ("wall_loops", "5"),
        ]),
        settings(&[
            ("bottom_shell_layers", "3"),
            ("extruder", "3"),
            ("sparse_infill_density", "30%"),
            ("top_shell_layers", "7"),
            ("wall_loops", "5"),
        ]),
    ];
    assert_eq!(saved(&target)[0], expected);
}

/// The preset is the edited one: its 4 bottom layers replace the object's 6, and a wall count that
/// the preset has in common with the copy is inherited where the object has none.
#[test]
fn a_part_paste_reads_the_edited_preset() {
    let mut target = project(
        &[("bottom_shell_layers", "6"), ("extruder", "1")],
        [&[], &[]],
        &[],
    );
    let overrides =
        ConfigOverrides::from_json(br#"{"bottom_shell_layers":"4","wall_loops":"5"}"#).unwrap();
    target
        .paste_settings(
            &[(0, Some(0))],
            &copied(&part_source(), Some(0)),
            &overrides,
        )
        .unwrap();
    assert_eq!(
        saved(&target)[0][1],
        settings(&[
            ("bottom_shell_layers", "4"),
            ("sparse_infill_density", "30%"),
            ("top_shell_layers", "7"),
        ])
    );
}

/// The settings from the file go along with a copy of the object.
#[test]
fn a_pasted_object_keeps_its_settings() {
    let mut session = project(
        &[("wall_loops", "4"), ("extruder", "1")],
        [&[("top_shell_layers", "7")], &[]],
        &[],
    );
    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    let objects = saved(&session);
    assert_eq!(objects[1], objects[0]);
}
