//! Slice a mesh-generated profile through both public slicing paths.

use std::{fmt::Write, fs, io::Cursor};

use ares_core::{generate_adaptive_layer_height_profile, load_project};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::runner::OrcaRunner;

use super::{ABSENT, layer_lines, reference, slice};

const HEIGHT: f64 = 5.0;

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

fn with_profile(project: &[u8], profile: &[f64]) -> Vec<u8> {
    let mut content = String::from("object_id=1|");
    for (i, value) in profile.iter().enumerate() {
        if i > 0 {
            content.push(';');
        }
        write!(content, "{value:.6}").unwrap();
    }
    content.push('\n');
    replace_members(project, &[("Metadata/layer_heights_profile.txt", content)])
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

fn replace_members(source: &[u8], edits: &[(&str, String)]) -> Vec<u8> {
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
