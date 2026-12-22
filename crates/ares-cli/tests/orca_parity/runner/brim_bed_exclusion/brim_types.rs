//! `Brim.cpp:687–720`: shared collision footprints clip the owner's generated area.

use std::fs;

use ares_core::{ConfigOverrides, GenerationMetadata, SliceError, SlicerContext};
use serde_json::json;

use super::{
    BrimMotion, BrimSegments, ONE_CUBE, crosses_rectangle, observe_brim_motions,
    project_with_settings, volume_definition,
};
use crate::runner::{OrcaRunner, application, native_api_cli::NativeCase};

const RING: &[u8] = include_bytes!("../../../../../../tests/parity/outer-inner-brim/rectangle.3mf");
const RING_HOLE: [(f64, f64); 2] = [(104.0, 116.0); 2];
const RING_OUTLINE: [(f64, f64); 2] = [(95.0, 125.0); 2];
const HOLE_VOLUME: [(f64, f64); 2] = [(109.0, 111.0), (104.5, 108.5)];
const OUTSIDE_VOLUME: [(f64, f64); 2] = [(109.0, 111.0), (90.0, 94.5)];
const EAR_VOLUME: [(f64, f64); 2] = [(134.0, 140.0), (130.0, 140.0)];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    OuterAndInner,
    InnerOnly,
    Ears,
}

#[derive(Clone, Copy)]
enum Band {
    Inner,
    Outer,
}

impl Style {
    fn project(self, active: Option<Band>) -> Vec<u8> {
        let (archive, brim_type) = match self {
            Self::OuterAndInner => (RING, "outer_and_inner"),
            Self::InnerOnly => (RING, "inner_only"),
            Self::Ears => (ONE_CUBE.archive, "brim_ears"),
        };
        let volume = active.map_or_else(String::new, |band| {
            volume_definition("0..0.25", self.bounds(band as usize))
        });
        project_with_settings(archive, |settings| {
            settings.insert("brim_type".to_owned(), json!(brim_type));
            settings.insert("bed_exclude_volume_mode".to_owned(), json!("shared"));
            settings.insert("bed_exclude_volumes".to_owned(), json!(volume));
        })
    }

    fn bounds(self, band: usize) -> [(f64, f64); 2] {
        match (self, band) {
            (_, 0) => HOLE_VOLUME,
            (Self::Ears, _) => EAR_VOLUME,
            _ => OUTSIDE_VOLUME,
        }
    }

    fn present(self) -> [bool; 2] {
        [self != Self::Ears, self != Self::InnerOnly]
    }

    fn motions(self, gcode: &str) -> [Vec<BrimMotion>; 2] {
        let mut bands = [Vec::new(), Vec::new()];
        observe_brim_motions(gcode, |motion| {
            assert!((motion.z - 0.2).abs() < 1e-6, "brim is on the first layer");
            let [start, end] = motion.xy;
            let outer = self == Self::Ears || !crosses_rectangle(start, end, RING_OUTLINE);
            assert!(
                outer || motion.xy.into_iter().all(inside_ring_hole),
                "inner brim segment stays inside the ring hole"
            );
            bands[usize::from(outer)].push(motion);
        });
        bands
    }

    fn counts(self, bands: &[Vec<BrimMotion>; 2]) -> [BrimSegments; 2] {
        std::array::from_fn(|index| BrimSegments {
            segments: bands[index].len(),
            crossings: bands[index]
                .iter()
                .filter(|motion| {
                    let [start, end] = motion.xy;
                    crosses_rectangle(start, end, self.bounds(index))
                })
                .count(),
        })
    }
}

fn inside_ring_hole(point: [f64; 2]) -> bool {
    point
        .into_iter()
        .zip(RING_HOLE)
        .all(|(value, (min, max))| min < value && value < max)
}

fn check(style: Style, active: Option<Band>, label: &str, refuses_travel_avoidance: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = style.project(active);
    let native = NativeCase::slice_live(&runner, &project, label);
    let reference = style.motions(&native.native);
    let native_counts = style.counts(&reference);
    for (index, counts) in native_counts.iter().enumerate() {
        let present = style.present()[index];
        assert_eq!(counts.segments > 0, present, "Native brim band {index}");
        assert_eq!(
            counts.crossings > 0,
            present && active.map(|band| band as usize) != Some(index),
            "Native volume crossings in band {index} at {:?}",
            native.root,
        );
    }

    let metadata = GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0);
    if let Some(target) = active.filter(|_| style == Style::OuterAndInner) {
        let empty = NativeCase::slice_live(&runner, &style.project(None), "brim-band-control-");
        let compare = style.motions(&empty.native);
        let other = 1 - target as usize;
        assert!(
            reference[other] == compare[other],
            "Native's untargeted band must not change"
        );
    }
    if refuses_travel_avoidance {
        let feature = assert_travel_avoidance_refusal(&native, &project, metadata);
        fs::write(
            native.root.join("brim-crossings.json"),
            serde_json::to_vec(&json!({"native": native_counts, "api_error": feature})).unwrap(),
        )
        .unwrap();
        return;
    }

    let (api, cli) = if active.is_some() {
        slice_ares(&native, &project, metadata)
    } else {
        native.compare(metadata)
    };
    let api = style.motions(std::str::from_utf8(&api).unwrap());
    let cli = style.motions(std::str::from_utf8(&cli).unwrap());
    let api_counts = style.counts(&api);
    let cli_counts = style.counts(&cli);
    fs::write(
        native.root.join("brim-crossings.json"),
        serde_json::to_vec(&json!({"native": native_counts, "api": api_counts, "cli": cli_counts}))
            .unwrap(),
    )
    .unwrap();
    if let Some(target) = active.filter(|_| style == Style::OuterAndInner) {
        let other = 1 - target as usize;
        assert!(
            api[other] == reference[other] && cli[other] == reference[other],
            "API and CLI must preserve the untargeted band at {:?}",
            native.root
        );
    }
    assert_eq!(
        (api_counts, cli_counts),
        (native_counts, native_counts),
        "API and CLI brim band segments and volume crossings at {:?}",
        native.root,
    );
}

const TRAVEL_AVOIDANCE_FEATURE: &str = "bed_exclude_volumes travel avoidance";

pub(super) fn assert_travel_avoidance_refusal(
    native: &NativeCase,
    project: &[u8],
    metadata: GenerationMetadata,
) -> String {
    let api = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            project,
            metadata,
            None,
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ));
    let feature = match api {
        Err(SliceError::UnsupportedProjectFeature(feature)) => {
            assert_eq!(feature, TRAVEL_AVOIDANCE_FEATURE);
            feature
        }
        Err(other) => panic!("unexpected API error at {:?}: {other:?}", native.root),
        Ok(_) => panic!("API unexpectedly sliced at {:?}", native.root),
    };
    fs::write(native.root.join("ares.api.error"), format!("{feature}\n")).unwrap();
    let cli_path = native.root.join("ares.cli.gcode");
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&cli_path)
        .arg(native.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(native.root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert_eq!(cli.status.code(), Some(1), "CLI at {:?}", native.root);
    assert_eq!(
        String::from_utf8(cli.stderr).unwrap(),
        format!("Error: unsupported project feature: {TRAVEL_AVOIDANCE_FEATURE}\n"),
        "CLI at {:?}",
        native.root
    );
    feature
}

pub(super) fn slice_ares(
    native: &NativeCase,
    project: &[u8],
    metadata: GenerationMetadata,
) -> (Vec<u8>, Vec<u8>) {
    let api = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            project,
            metadata,
            None,
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ))
        .unwrap();
    fs::write(native.root.join("ares.api.gcode"), &api).unwrap();
    let cli_path = native.root.join("ares.cli.gcode");
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&cli_path)
        .arg(native.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(native.root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert!(cli.status.success(), "CLI at {:?}", native.root);
    (api, fs::read(cli_path).unwrap())
}

#[test]
fn empty_volume_keeps_both_bands_of_outer_and_inner_brim() {
    check(
        Style::OuterAndInner,
        None,
        "outer-and-inner-volume-empty-",
        false,
    );
}

#[test]
fn hole_volume_refuses_outer_and_inner_brim_until_travel_avoidance_ported() {
    check(
        Style::OuterAndInner,
        Some(Band::Inner),
        "outer-and-inner-volume-hole-",
        true,
    );
}

#[test]
fn outside_volume_clips_only_outer_band_of_outer_and_inner_brim() {
    check(
        Style::OuterAndInner,
        Some(Band::Outer),
        "outer-and-inner-volume-outside-",
        false,
    );
}

#[test]
fn empty_volume_keeps_inner_only_brim_crossing() {
    check(Style::InnerOnly, None, "inner-only-volume-empty-", false);
}

#[test]
fn hole_volume_refuses_inner_only_brim_until_travel_avoidance_ported() {
    check(
        Style::InnerOnly,
        Some(Band::Inner),
        "inner-only-volume-hole-",
        true,
    );
}

#[test]
fn empty_volume_keeps_brim_ear_crossing() {
    check(Style::Ears, None, "brim-ears-volume-empty-", false);
}

#[test]
fn first_layer_volume_clips_brim_ear() {
    check(
        Style::Ears,
        Some(Band::Outer),
        "brim-ears-volume-active-",
        false,
    );
}
