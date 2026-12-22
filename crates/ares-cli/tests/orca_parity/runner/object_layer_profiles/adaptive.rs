//! Slice a mesh-generated profile through both public slicing paths.

use std::{
    env,
    fmt::Write,
    fs,
    io::{Cursor, Read},
};

use ares_core::{
    HeightProfileSmoothingParams, LayerHeightEditAction, LayerHeightEditStamp,
    adjust_layer_height_profile, generate_adaptive_layer_height_profile, load_project,
    smooth_layer_height_profile,
};
use serde_json::{Map, Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::runner::OrcaRunner;

use super::{ABSENT, compare_case, layer_lines, reference, slice};

const HEIGHT: f64 = 5.0;
const PROFILE_MEMBER: &str = "Metadata/layer_heights_profile.txt";

#[tokio::test]
async fn adaptive_layer_profile_changes_dome_schedule_with_quality_and_matches_native() {
    let input = dome_project();
    let project = load_project(&input).unwrap();
    let regular = generate_adaptive_layer_height_profile(&project, 0, 0.5).unwrap();
    let fine = generate_adaptive_layer_height_profile(&project, 0, 0.15).unwrap();
    for profile in [&regular, &fine] {
        assert_eq!(&profile[..4], &[0.0, 0.3, 0.3, 0.3]);
        assert_eq!(profile[profile.len() - 2], HEIGHT);
    }

    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let directory = tempfile::Builder::new()
        .prefix("adaptive-layer-profile-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let mut schedules = Vec::new();
    for (name, bytes) in [
        ("fixed", input.clone()),
        ("regular", with_profile(&input, &regular)),
        ("fine", with_profile(&input, &fine)),
    ] {
        let native = reference(&runner, name, &bytes, &directory, None);
        let ares = slice(&bytes, None).await.unwrap();
        fs::write(directory.join(name).join("native.gcode"), &native).unwrap();
        fs::write(directory.join(name).join("ares.gcode"), &ares).unwrap();
        crate::golden::compare_ordered_bytes_generator_only(&native, &ares)
            .unwrap_or_else(|error| panic!("{name}: {error}; {directory:?}"));
        schedules.push(
            layer_lines(&native)
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        );
    }
    let [fixed, regular, fine] = schedules.as_slice() else {
        unreachable!()
    };
    assert_ne!(fixed, regular, "{directory:?}");
    assert!(fine.len() > regular.len(), "{directory:?}");
}

#[tokio::test]
async fn smoothing_changes_dome_schedule_and_matches_native() {
    let input = dome_project();
    let project = load_project(&input).unwrap();
    let generated = generate_adaptive_layer_height_profile(&project, 0, 0.5).unwrap();
    let smoothed = smooth_layer_height_profile(
        &project,
        0,
        &generated,
        HeightProfileSmoothingParams::default(),
    )
    .unwrap();
    assert_eq!(&smoothed[..4], &generated[..4]);
    assert!(smoothed.iter().step_by(2).eq(generated.iter().step_by(2)));
    assert_ne!(smoothed, generated);
    compare_case(
        "smoothed-dome",
        &with_profile(&input, &smoothed),
        &with_profile(&input, &generated),
        None,
        true,
    )
    .await;
}

#[tokio::test]
async fn smoothing_matches_native_gui_saved_knots_and_slice() {
    let (source, saved) = match (
        env::var_os("ARES_ADAPTIVE_LAYER_SMOOTH_GUI_INPUT"),
        env::var_os("ARES_ADAPTIVE_LAYER_SMOOTH_GUI_SAVE"),
    ) {
        (Some(source), Some(saved)) => (source, saved),
        (None, None) => return,
        _ => panic!("set both the original project and the Native GUI save for smoothing"),
    };
    let input = fs::read(source).unwrap();
    let mut gui = ZipArchive::new(fs::File::open(saved).unwrap()).unwrap();
    let mut expected = String::new();
    gui.by_name(PROFILE_MEMBER)
        .unwrap()
        .read_to_string(&mut expected)
        .unwrap();

    let project = load_project(&input).unwrap();
    let generated = generate_adaptive_layer_height_profile(&project, 0, 0.5).unwrap();
    let smoothed = smooth_layer_height_profile(
        &project,
        0,
        &generated,
        HeightProfileSmoothingParams::default(),
    )
    .unwrap();
    let actual = profile_member(&smoothed);
    let fields = |text: &str| {
        text.trim_end()
            .strip_prefix("object_id=1|")
            .unwrap()
            .split(';')
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let (expected, actual) = (fields(&expected), fields(&actual));
    assert_eq!(actual.len(), expected.len(), "GUI profile length");
    let (actual, actual_remainder) = actual.as_chunks::<2>();
    let (expected, expected_remainder) = expected.as_chunks::<2>();
    assert!(actual_remainder.is_empty() && expected_remainder.is_empty());
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        assert_eq!(actual, expected, "GUI profile knot {index}");
    }
    compare_case(
        "smoothed-gui-dome",
        &with_profile(&input, &smoothed),
        &with_profile(&input, &generated),
        None,
        true,
    )
    .await;
}

#[tokio::test]
async fn belt_dome_adaptive_smooth_and_brush_profiles_match_native() {
    let input = belt_dome_project();
    let project = load_project(&input).unwrap();
    let generated = generate_adaptive_layer_height_profile(&project, 0, 0.5).unwrap();
    assert_eq!(&generated[..4], &[0.0, 0.3, 0.3, 0.3]);
    assert_eq!(generated[generated.len() - 2], HEIGHT);
    let smoothed = smooth_layer_height_profile(
        &project,
        0,
        &generated,
        HeightProfileSmoothingParams::default(),
    )
    .unwrap();
    assert_ne!(smoothed, generated);
    let adjusted = adjust_layer_height_profile(
        &project,
        0,
        &generated,
        LayerHeightEditStamp {
            z: 2.7,
            delta: f64::from(0.005_f32),
            band_width: 2.0,
            action: LayerHeightEditAction::Decrease,
        },
    )
    .unwrap();
    assert_ne!(adjusted, generated);
    compare_case(
        "belt-adaptive-dome",
        &with_profile(&input, &smoothed),
        &input,
        None,
        false,
    )
    .await;
}

#[test]
fn smoothing_can_keep_minimum_heights_without_moving_knots() {
    let project = load_project(dome_project()).unwrap();
    let generated = generate_adaptive_layer_height_profile(&project, 0, 0.5).unwrap();
    let params = HeightProfileSmoothingParams {
        radius: 1,
        keep_min: true,
    };
    let smoothed = smooth_layer_height_profile(&project, 0, &generated, params).unwrap();
    assert_eq!(&smoothed[..4], &generated[..4]);
    assert!(smoothed.iter().step_by(2).eq(generated.iter().step_by(2)));
    assert!(
        smoothed
            .iter()
            .skip(1)
            .step_by(2)
            .zip(generated.iter().skip(1).step_by(2))
            .all(|(new, old)| new <= old)
    );
    assert_ne!(smoothed, generated);
    let zero_radius = HeightProfileSmoothingParams {
        radius: 0,
        ..params
    };
    assert_eq!(
        smooth_layer_height_profile(&project, 0, &generated, zero_radius).unwrap(),
        smoothed
    );
    let short = &generated[..8];
    assert_eq!(
        smooth_layer_height_profile(&project, 0, short, params).unwrap(),
        short
    );
}

#[tokio::test]
async fn manually_edited_dome_changes_the_slice_schedule_and_matches_native() {
    let input = dome_project();
    let project = load_project(&input).unwrap();
    let mut profile = vec![0.0, 0.3, 0.3, 0.3, 0.3, 0.2, HEIGHT, 0.2];
    for z in [2.7, 2.8, 2.9] {
        profile = adjust_layer_height_profile(
            &project,
            0,
            &profile,
            LayerHeightEditStamp {
                z,
                delta: f64::from(0.005_f32),
                band_width: 2.0,
                action: LayerHeightEditAction::Decrease,
            },
        )
        .unwrap();
    }
    compare_case(
        "brushed-dome",
        &with_profile(&input, &profile),
        &input,
        None,
        true,
    )
    .await;
}

fn belt_dome_project() -> Vec<u8> {
    let input = dome_project();
    let settings = {
        let mut archive = ZipArchive::new(Cursor::new(input.as_slice())).unwrap();
        let mut settings = String::new();
        std::io::Read::read_to_string(
            &mut archive.by_name("Metadata/project_settings.config").unwrap(),
            &mut settings,
        )
        .unwrap();
        settings
    };
    let mut config: Map<String, Value> = serde_json::from_str(&settings).unwrap();
    for (key, value) in [
        ("belt_printer", "1"),
        ("belt_slice_rotation", "x"),
        ("belt_slice_rotation_angle", "90"),
        ("gcode_remap_x", "rev_x"),
        ("gcode_remap_y", "pos_z"),
        ("gcode_remap_z", "pos_y"),
        ("enable_arc_fitting", "disabled"),
    ] {
        config.insert(key.into(), json!(value));
    }
    replace_members(
        &input,
        &[(
            "Metadata/project_settings.config",
            serde_json::to_string(&config).unwrap(),
        )],
    )
}

fn with_profile(project: &[u8], profile: &[f64]) -> Vec<u8> {
    replace_members(project, &[(PROFILE_MEMBER, profile_member(profile))])
}

fn profile_member(profile: &[f64]) -> String {
    let mut content = String::from("object_id=1|");
    for (i, value) in profile.iter().enumerate() {
        if i > 0 {
            content.push(';');
        }
        write!(content, "{value:.6}").unwrap();
    }
    content.push('\n');
    content
}

fn dome_project() -> Vec<u8> {
    use std::f64::consts::{FRAC_PI_2, TAU};

    // An elliptical crown on a short cylindrical foot, independent of the layer profile.
    const SIDES: usize = 24;
    const CROWN_RINGS: usize = 9;
    const FOOT: f64 = 1.25;
    const RADIUS: f64 = 7.0;
    let mut vertices = String::from("<vertices>");
    for (radius, z) in [(RADIUS, 0.0), (RADIUS, FOOT)]
        .into_iter()
        .chain((1..CROWN_RINGS).map(|i| {
            let a = FRAC_PI_2 * i as f64 / CROWN_RINGS as f64;
            (RADIUS * a.cos(), FOOT + (HEIGHT - FOOT) * a.sin())
        }))
    {
        for i in 0..SIDES {
            let a = TAU * i as f64 / SIDES as f64;
            let (sin, cos) = a.sin_cos();
            write!(
                vertices,
                r#"<vertex x="{:.6}" y="{:.6}" z="{z:.6}"/>"#,
                radius * cos,
                radius * sin
            )
            .unwrap();
        }
    }
    let bottom = (CROWN_RINGS + 1) * SIDES;
    let top = bottom + 1;
    write!(
        vertices,
        r#"<vertex x="0" y="0" z="0"/><vertex x="0" y="0" z="{HEIGHT}"/></vertices>"#
    )
    .unwrap();
    let mut triangles = String::from("<triangles>");
    let mut face = |a, b, c| {
        write!(triangles, r#"<triangle v1="{a}" v2="{b}" v3="{c}"/>"#).unwrap();
    };
    for i in 0..SIDES {
        let j = (i + 1) % SIDES;
        face(bottom, j, i);
        face(top, bottom - SIDES + i, bottom - SIDES + j);
        for a in (0..bottom - SIDES).step_by(SIDES) {
            face(a + i, a + j, a + SIDES + j);
            face(a + i, a + SIDES + j, a + SIDES + i);
        }
    }
    triangles.push_str("</triangles>");
    let mesh_path = "3D/Objects/boundary.stl_1.model";
    let mut archive = ZipArchive::new(Cursor::new(ABSENT)).unwrap();
    let mut read = |path: &str| {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut archive.by_name(path).unwrap(), &mut text).unwrap();
        text
    };
    let mesh = read(mesh_path);
    let (before, rest) = mesh.split_once("<vertices>").unwrap();
    let (_, after) = rest.split_once("</triangles>").unwrap();
    let model_path = "3D/3dmodel.model";
    let model = read(model_path).replace(
        "1 0 0 0 1 0 0 0 1 0 0 0.300000012",
        "1 0 0 0 1 0 0 0 1 0 0 0",
    );
    let settings_path = "Metadata/model_settings.config";
    let settings = read(settings_path).replace("0.30000001192092896", "0");
    replace_members(
        ABSENT,
        &[
            (mesh_path, format!("{before}{vertices}{triangles}{after}")),
            (model_path, model),
            (settings_path, settings),
        ],
    )
}

pub(super) fn replace_members(source: &[u8], edits: &[(&str, String)]) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..source.len() {
        let entry = source.by_index(i).unwrap();
        if !edits.iter().any(|(path, _)| *path == entry.name()) {
            output.raw_copy_file(entry).unwrap();
        }
    }
    for (path, content) in edits {
        output
            .start_file(*path, SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut output, content.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}
