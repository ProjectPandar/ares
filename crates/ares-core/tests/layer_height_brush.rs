use std::{
    env,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

use ares_core::{
    LayerHeightEditAction, LayerHeightEditStamp, SliceError, adjust_layer_height_profile,
    load_project,
};

use zip::ZipArchive;

const DOME: &[u8] = include_bytes!("../../../tests/parity/object-layer-profiles/dome.3mf");
const WITH_LAYER_RANGE: &[u8] = include_bytes!(
    "../../../.generated-fixtures/tests/parity/validation/object-range-layer-height.3mf"
);
const WITH_RAFT: &[u8] =
    include_bytes!("../../../tests/parity/support-contact-overlap/x1c-two-layer-raft.3mf");

fn stamp(
    action: LayerHeightEditAction,
    z: f64,
    delta: f64,
    band_width: f64,
) -> LayerHeightEditStamp {
    LayerHeightEditStamp {
        action,
        z,
        delta,
        band_width,
    }
}

fn assert_profile(actual: &[f64], expected: &[[f64; 2]]) {
    let (actual, remainder) = actual.as_chunks::<2>();
    assert!(remainder.is_empty());
    assert_eq!(actual.len(), expected.len(), "number of profile knots");
    for (index, (&[z, height], &[expected_z, expected_height])) in
        actual.iter().zip(expected).enumerate()
    {
        assert!((z - expected_z).abs() < 1e-12, "knot {index} Z: {z}");
        assert!(
            (height - expected_height).abs() < 1e-12,
            "knot {index} at Z {z}: expected height {expected_height}, got {height}"
        );
    }
}

#[test]
fn increasing_at_the_top_changes_the_endpoint_and_saturates_at_the_maximum() {
    let project = load_project(DOME).unwrap();
    let original = [0.0, 0.3, 0.3, 0.3, 0.3, 0.35, 6.0, 0.35];
    let edit = stamp(LayerHeightEditAction::Increase, 6.0, 0.04, 0.4);

    let edited = adjust_layer_height_profile(&project, 0, &original, edit).unwrap();
    assert_profile(
        &edited,
        &[
            [0.0, 0.3],
            [0.3, 0.3],
            [0.3, 0.35],
            [5.8, 0.35],
            [5.9, 0.355],
            [6.0, 0.36],
        ],
    );
    assert_eq!(
        adjust_layer_height_profile(&project, 0, &edited, edit).unwrap(),
        edited
    );
}

#[test]
fn decreasing_at_a_step_uses_the_thinner_side_to_limit_the_change() {
    let project = load_project(DOME).unwrap();
    let original = [
        0.0, 0.3, 0.3, 0.3, 0.3, 0.2, 1.25, 0.2, 1.25, 0.09, 6.0, 0.09,
    ];
    let edited = adjust_layer_height_profile(
        &project,
        0,
        &original,
        stamp(LayerHeightEditAction::Decrease, 1.25, 0.04, 0.5),
    )
    .unwrap();

    // The center sits on a 0.20 to 0.09 mm step. With a minimum of 0.08 mm,
    // the cut is at most 0.01 mm, tapered at the two inner and two outer samples.
    assert_profile(
        &edited,
        &[
            [0.0, 0.3],
            [0.3, 0.3],
            [0.3, 0.2],
            [1.0, 0.2],
            [1.1, 0.19654508497187474],
            [1.2, 0.19095491502812526],
            [1.3, 0.08095491502812526],
            [1.4, 0.08654508497187474],
            [6.0, 0.09],
        ],
    );
}

#[test]
fn reducing_thick_and_thin_samples_toward_nominal_keeps_them_from_crossing_it() {
    let project = load_project(DOME).unwrap();
    let original = [
        0.0, 0.3, 0.3, 0.3, 0.3, 0.2, 1.8, 0.18, 1.9, 0.19, 2.0, 0.26, 2.1, 0.21, 2.2, 0.22, 6.0,
        0.2,
    ];
    let edited = adjust_layer_height_profile(
        &project,
        0,
        &original,
        stamp(LayerHeightEditAction::Reduce, 2.0, 0.04, 0.4),
    )
    .unwrap();

    assert_profile(
        &edited,
        &[
            [0.0, 0.3],
            [0.3, 0.3],
            [0.3, 0.2],
            [1.8, 0.18],
            [1.9, 0.2],
            [2.0, 0.22],
            [2.1, 0.2],
            [2.2, 0.22],
            [6.0, 0.2],
        ],
    );
}

#[test]
fn smoothing_a_local_peak_preserves_the_neighboring_layers() {
    let project = load_project(DOME).unwrap();
    let original = [
        0.0, 0.3, 0.3, 0.3, 0.3, 0.2, 2.0, 0.2, 2.1, 0.28, 2.2, 0.2, 6.0, 0.2,
    ];
    let edited = adjust_layer_height_profile(
        &project,
        0,
        &original,
        stamp(LayerHeightEditAction::Smooth, 2.1, 0.005, 0.2),
    )
    .unwrap();

    // Six halvings of the 0.08 mm peak above its neighbors leave 0.00125 mm.
    assert_profile(
        &edited,
        &[
            [0.0, 0.3],
            [0.3, 0.3],
            [0.3, 0.2],
            [2.0, 0.2],
            [2.1, 0.20125],
            [2.2, 0.2],
            [6.0, 0.2],
        ],
    );
}

#[test]
fn stamps_below_the_fixed_first_layer_or_above_the_object_leave_the_profile_unchanged() {
    let project = load_project(DOME).unwrap();
    let original = [0.0, 0.3, 0.3, 0.3, 0.3, 0.2, 6.0, 0.2];
    for z in [0.25, 6.01] {
        let edit = stamp(LayerHeightEditAction::Decrease, z, 0.005, 2.0);
        assert_eq!(
            adjust_layer_height_profile(&project, 0, &original, edit).unwrap(),
            original
        );
    }
}

#[test]
fn stamps_centered_inside_an_explicit_height_range_leave_the_profile_unchanged() {
    let project = load_project(WITH_LAYER_RANGE).unwrap();
    let original = [0.0, 0.3, 0.3, 0.3, 0.3, 0.1, 0.6, 0.1];
    let edit = stamp(LayerHeightEditAction::Increase, 0.45, 0.005, 0.2);
    assert_eq!(
        adjust_layer_height_profile(&project, 0, &original, edit).unwrap(),
        original
    );
}

#[test]
fn editing_at_the_base_with_a_variable_first_layer_requires_a_preceding_knot() {
    let project = load_project(WITH_RAFT).unwrap();
    let original = [0.0, 0.2, 7.5, 0.2];
    let edit = stamp(LayerHeightEditAction::Increase, 0.5, 0.005, 2.0);
    assert!(matches!(
        adjust_layer_height_profile(&project, 0, &original, edit),
        Err(SliceError::InvalidInput(_))
    ));
    let inside = LayerHeightEditStamp { z: 2.5, ..edit };
    assert_ne!(
        adjust_layer_height_profile(&project, 0, &original, inside).unwrap(),
        original
    );
}

#[test]
fn manual_brush_strokes_match_the_profiles_saved_by_orcaslicer() {
    let Some(saves) = env::var_os("ARES_LAYER_HEIGHT_BRUSH_GUI_SAVES").map(PathBuf::from) else {
        eprintln!("SKIPPED: OrcaSlicer GUI saves unavailable (ARES_LAYER_HEIGHT_BRUSH_GUI_SAVES)");
        return;
    };
    let project = load_project(DOME).unwrap();
    let mut profile = vec![0.0, 0.3, 0.3, 0.3, 0.3, 0.2, 6.0, 0.2];
    let strokes = [
        ("decrease", LayerHeightEditAction::Decrease, [452.0, 464.0]),
        ("increase", LayerHeightEditAction::Increase, [390.0, 402.0]),
        ("reduce", LayerHeightEditAction::Reduce, [457.0, 466.0]),
        ("smooth", LayerHeightEditAction::Smooth, [467.0, 479.0]),
    ];
    for (name, action, pointer_positions) in strokes {
        // Recorded X11 canvas spans screen Y 130..850. Orca computes Z as a float.
        for pointer_y in pointer_positions {
            let z = 6.0f32 * (850.0 - pointer_y - 1.0) / 720.0;
            let edit = stamp(action, f64::from(z), f64::from(0.005f32), 2.0);
            profile = adjust_layer_height_profile(&project, 0, &profile, edit).unwrap();
        }

        assert_saved_profile(&saves.join(format!("{name}.3mf")), &profile);
    }
}

#[test]
fn browser_stroke_saves_the_profile_returned_by_the_public_core_operation() {
    let Some(output) = env::var_os("ARES_LAYER_HEIGHT_BRUSH_BROWSER_OUTPUT").map(PathBuf::from)
    else {
        eprintln!(
            "SKIPPED: browser stroke capture unavailable (ARES_LAYER_HEIGHT_BRUSH_BROWSER_OUTPUT)"
        );
        return;
    };
    let positions: [f64; 3] =
        serde_json::from_reader(File::open(output.join("brush-stamps.json")).unwrap()).unwrap();
    let project = load_project(DOME).unwrap();
    let mut profile = vec![0.0, 0.3, 0.3, 0.3, 0.3, 0.2, 6.0, 0.2];
    for z in positions {
        let edit = stamp(
            LayerHeightEditAction::Decrease,
            z,
            f64::from(0.005_f32),
            2.0,
        );
        profile = adjust_layer_height_profile(&project, 0, &profile, edit).unwrap();
    }
    assert_saved_profile(&output.join("brush-painted.3mf"), &profile);
}

fn assert_saved_profile(path: &Path, profile: &[f64]) {
    let file = File::open(path).unwrap_or_else(|error| panic!("{path:?}: {error}"));
    let mut archive = ZipArchive::new(file).unwrap();
    let mut expected = String::new();
    archive
        .by_name("Metadata/layer_heights_profile.txt")
        .unwrap()
        .read_to_string(&mut expected)
        .unwrap();
    let expected = expected.trim_end().strip_prefix("object_id=1|").unwrap();
    let fields = expected.split(';');
    assert_eq!(
        profile.len(),
        fields.clone().count(),
        "{path:?} profile length"
    );
    for (index, (value, expected)) in profile.iter().zip(fields).enumerate() {
        assert_eq!(
            format!("{value:.6}"),
            expected,
            "{path:?} profile value {index}"
        );
    }
}
