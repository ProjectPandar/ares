//! `docs/architecture/2026-12-25-object-settings-clipboard.md`: height ranges copied between objects
//! (`GUI_ObjectList.cpp:1309-1365`).

use ares_core::{PlaterSession, SettingsClipboard};

use super::plater_settings_clipboard::{RANGES, Settings, project, saved_member, settings};

const LOW: &[(&str, &str)] = &[("extruder", "0"), ("layer_height", "0.1")];
const LOW_WALLS: &[(&str, &str)] = &[
    ("extruder", "0"),
    ("layer_height", "0.1"),
    ("wall_loops", "4"),
];
const HIGH: &[(&str, &str)] = &[("extruder", "0"), ("layer_height", "0.28")];

/// `(limits, options)` of the first object's saved ranges.
fn ranges(session: &PlaterSession) -> Vec<([f64; 2], Settings)> {
    let Some(text) = saved_member(session, RANGES) else {
        return Vec::new();
    };
    let attribute = |text: &str, name: &str| {
        let start = text.find(name).unwrap() + name.len();
        text[start..].split('"').next().unwrap().to_owned()
    };
    text.split("<range ")
        .skip(1)
        .map(|range| {
            let limit = |name| attribute(range, name).parse().unwrap();
            let options = range
                .split("<option ")
                .skip(1)
                .map(|option| {
                    let value = option.split('>').nth(1).unwrap().split('<').next().unwrap();
                    (attribute(option, "opt_key=\""), value.to_owned())
                })
                .collect();
            ([limit("min_z=\""), limit("max_z=\"")], options)
        })
        .collect()
}

#[test]
fn pasted_ranges_join_those_of_the_object() {
    let source = project(&[], [&[], &[]], &[([0.4, 2.0], LOW), ([4.0, 6.0], HIGH)]);
    let mut clipboard = SettingsClipboard::default();
    source.copy_layer_ranges(0, None, &mut clipboard).unwrap();

    let mut target = project(
        &[],
        [&[], &[]],
        &[([0.4, 2.0], LOW_WALLS), ([3.0, 5.0], LOW)],
    );
    let before = target.snapshot();
    target.paste_layer_ranges(0, &clipboard).unwrap();
    assert_eq!(
        ranges(&target),
        [
            ([0.4, 2.0], settings(LOW_WALLS)),
            ([3.0, 5.0], settings(LOW)),
            ([4.0, 6.0], settings(HIGH)),
        ]
    );
    target.load_snapshot(&before);
    assert_eq!(ranges(&target).len(), 2);
}

/// Range rows add to the copy (`:1326-1334`); the "Layers" row replaces it (`:1321-1325`).
#[test]
fn single_ranges_collect_in_the_clipboard() {
    let source = project(&[], [&[], &[]], &[([0.4, 2.0], LOW), ([4.0, 6.0], HIGH)]);
    let other = project(&[], [&[], &[]], &[([7.0, 8.0], LOW)]);
    let mut clipboard = SettingsClipboard::default();
    let limits = |clipboard: &SettingsClipboard| {
        let mut target = project(&[], [&[], &[]], &[]);
        target.paste_layer_ranges(0, clipboard).unwrap();
        ranges(&target)
            .into_iter()
            .map(|(limits, _)| limits)
            .collect::<Vec<_>>()
    };
    source
        .copy_layer_ranges(0, Some(&[[4.0, 6.0]]), &mut clipboard)
        .unwrap();
    assert_eq!(limits(&clipboard), [[4.0, 6.0]]);
    other
        .copy_layer_ranges(0, Some(&[[7.0, 8.0]]), &mut clipboard)
        .unwrap();
    source
        .copy_layer_ranges(0, Some(&[[0.4, 2.0]]), &mut clipboard)
        .unwrap();
    assert_eq!(limits(&clipboard), [[0.4, 2.0], [4.0, 6.0], [7.0, 8.0]]);
    other.copy_layer_ranges(0, None, &mut clipboard).unwrap();
    assert_eq!(limits(&clipboard), [[7.0, 8.0]]);
}
