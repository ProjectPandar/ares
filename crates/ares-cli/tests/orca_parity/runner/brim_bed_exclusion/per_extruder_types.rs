//! `Brim.cpp:687–720` selects the collision mask by the brim owner's tool.

use std::fs;

use ares_core::GenerationMetadata;
use serde_json::json;

use super::{
    BrimSegments,
    brim_types::{assert_travel_avoidance_refusal, slice_ares},
    crosses_rectangle, observe_brim_motions, project_with_settings, volume_definition,
};
use crate::runner::{OrcaRunner, native_api_cli::NativeCase};

type Rectangle = [(f64, f64); 2];

const J1: &[u8] =
    include_bytes!("../../../../../../tests/parity/brim-collision-volumes/j1-per-extruder.3mf");
const J1_RINGS: &[u8] = include_bytes!(
    "../../../../../../tests/parity/brim-collision-volumes/j1-per-extruder-inner-only-empty.3mf"
);
const OUTSIDE: Rectangle = [(161.5, 168.0), (50.0, 136.0)];
const HOLES: [Rectangle; 2] = [
    [(143.0, 145.5), (51.0, 59.0)],
    [(143.0, 145.5), (111.0, 119.0)],
];

#[derive(Clone, Copy)]
enum Style {
    OuterAndInner,
    InnerOnly,
    Ears,
}

impl Style {
    fn bounds(self) -> [Rectangle; 2] {
        match self {
            Self::OuterAndInner | Self::Ears => [OUTSIDE; 2],
            Self::InnerOnly => HOLES,
        }
    }

    fn project(self, selected_tool: Option<usize>) -> Vec<u8> {
        let (archive, kind) = match self {
            Self::OuterAndInner => (J1, "outer_and_inner"),
            Self::InnerOnly => (J1_RINGS, "inner_only"),
            Self::Ears => (J1, "brim_ears"),
        };
        let mut slots = [String::new(), String::new()];
        if let Some(tool) = selected_tool {
            let [first, second] = self.bounds();
            let footprint = volume_definition("0..0.25", first);
            slots[tool] = if first == second {
                footprint
            } else {
                format!("{footprint}|{}", volume_definition("0..0.25", second))
            };
        }
        project_with_settings(archive, |settings| {
            settings.insert("brim_type".to_owned(), json!(kind));
            settings.insert("bed_exclude_volume_mode".to_owned(), json!("per_extruder"));
            settings.insert("extruder_bed_exclude_volumes".to_owned(), json!(slots));
        })
    }

    fn counts(self, gcode: &str) -> [BrimSegments; 2] {
        let mut counts = [BrimSegments::default(); 2];
        let bounds = self.bounds();
        observe_brim_motions(gcode, |motion| {
            let [start, end] = motion.xy;
            let band = usize::from(start[1] >= 95.0);
            assert_eq!(band, usize::from(end[1] >= 95.0), "separate brims");
            assert_eq!(motion.tool, Some(band), "brim tool for band {band}");
            counts[band].segments += 1;
            counts[band].crossings += usize::from(crosses_rectangle(start, end, bounds[band]));
        });
        counts
    }
}

fn check(style: Style, selected_tool: Option<usize>, label: &str, refuses_travel_avoidance: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = style.project(selected_tool);
    let native = NativeCase::slice_live(&runner, &project, label);
    let reference = style.counts(&native.native);
    for (tool, counts) in reference.iter().enumerate() {
        assert!(counts.segments > 0, "Native must print a brim on T{tool}");
        assert_eq!(
            counts.crossings == 0,
            selected_tool == Some(tool),
            "Native footprint crossings on T{tool} at {:?}",
            native.root,
        );
    }

    let metadata = GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0);
    if refuses_travel_avoidance {
        let feature = assert_travel_avoidance_refusal(&native, &project, metadata);
        fs::write(
            native.root.join("brim-crossings.json"),
            serde_json::to_vec(&json!({"native": reference, "api_error": feature})).unwrap(),
        )
        .unwrap();
        return;
    }
    let (api, cli) = if selected_tool.is_none() {
        native.compare(metadata)
    } else {
        slice_ares(&native, &project, metadata)
    };
    let api = style.counts(std::str::from_utf8(&api).unwrap());
    let cli = style.counts(std::str::from_utf8(&cli).unwrap());
    fs::write(
        native.root.join("brim-crossings.json"),
        serde_json::to_vec(&json!({"native": reference, "api": api, "cli": cli})).unwrap(),
    )
    .unwrap();
    assert_eq!(
        (api, cli),
        (reference, reference),
        "API and CLI brim segments and footprint crossings by tool at {:?}",
        native.root,
    );
}

#[test]
fn empty_slots_keep_outer_and_inner_crossings_on_both_tools() {
    check(
        Style::OuterAndInner,
        None,
        "per-extruder-outer-inner-empty-",
        false,
    );
}

#[test]
fn first_slot_clips_only_first_outer_and_inner_brim() {
    check(
        Style::OuterAndInner,
        Some(0),
        "per-extruder-outer-inner-first-",
        false,
    );
}

#[test]
fn second_slot_clips_only_second_outer_and_inner_brim() {
    check(
        Style::OuterAndInner,
        Some(1),
        "per-extruder-outer-inner-second-",
        false,
    );
}

#[test]
fn empty_slots_keep_inner_only_crossings_on_both_tools() {
    check(
        Style::InnerOnly,
        None,
        "per-extruder-inner-only-empty-",
        false,
    );
}

#[test]
fn first_slot_inner_only_brim_refuses_until_travel_avoidance_ported() {
    check(
        Style::InnerOnly,
        Some(0),
        "per-extruder-inner-only-first-",
        true,
    );
}

#[test]
fn second_slot_inner_only_brim_refuses_until_travel_avoidance_ported() {
    check(
        Style::InnerOnly,
        Some(1),
        "per-extruder-inner-only-second-",
        true,
    );
}

#[test]
fn empty_slots_keep_ear_crossings_on_both_tools() {
    check(Style::Ears, None, "per-extruder-ears-empty-", false);
}

#[test]
fn first_slot_clips_only_first_brim_ear() {
    check(Style::Ears, Some(0), "per-extruder-ears-first-", false);
}

#[test]
fn second_slot_clips_only_second_brim_ear() {
    check(Style::Ears, Some(1), "per-extruder-ears-second-", false);
}
