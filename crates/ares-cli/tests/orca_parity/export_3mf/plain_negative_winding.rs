use std::{fmt::Write as _, fs, path::Path, process::Command};

use super::{OrcaRunner, archive_members, geometry_3mf};
use crate::load_settings_cli::preset_files;

#[test]
fn reverses_closed_inward_cube() {
    check(Shell::Inward, false);
}

#[test]
fn reverses_open_inward_cube_without_filling_it() {
    check(Shell::OpenInward, false);
}

#[test]
fn preserves_outward_cube() {
    check(Shell::Outward, false);
}

#[test]
fn preserves_outward_cube_with_translated_build_item() {
    check(Shell::Outward, true);
}

#[test]
fn preserves_one_reversed_facet_in_positive_cube() {
    check(Shell::Mixed, false);
}

#[test]
fn preserves_repeated_index_facet_in_positive_cube() {
    check(Shell::MixedRepeatedIndex, false);
}

#[derive(Clone, Copy)]
enum Shell {
    Outward,
    Inward,
    OpenInward,
    Mixed,
    MixedRepeatedIndex,
}

fn check(shell: Shell, translated: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = runner.work_dir();
    let presets = preset_files(dir, "BBL", "Bambu Lab X1 Carbon 0.4 nozzle");
    let machine_process = presets[..2].join(";");
    fs::write(dir.join("model.3mf"), cube(shell, translated)).unwrap();

    let export = |bin: &Path, archive: &str| {
        let result = crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(dir)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args([
                    "--load-settings",
                    &machine_process,
                    "--load-filaments",
                    &presets[2],
                    "--arrange",
                    "0",
                    "--orient",
                    "0",
                    "--export-3mf",
                    archive,
                    "model.3mf",
                ]),
        );
        assert!(
            result.status.success(),
            "{archive} failed in {}: {}",
            dir.display(),
            String::from_utf8_lossy(&result.stderr)
        );
        archive_members(&dir.join(archive))
            .into_iter()
            .find(|(name, _)| name == "3D/Objects/model_1.model")
            .unwrap()
            .1
    };
    let native = export(runner.bin(), "native.3mf");
    let native_xml = std::str::from_utf8(&native).unwrap();
    assert_eq!(native_xml.matches("<vertex ").count(), 8);
    assert_eq!(
        native_xml.matches("<triangle ").count(),
        if matches!(shell, Shell::OpenInward) {
            11
        } else {
            12
        }
    );
    let ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares.3mf");
    let mismatch = native.iter().zip(&ares).position(|(a, b)| a != b);
    assert!(
        native == ares,
        "3D/Objects/model_1.model differs at byte {mismatch:?} (Native {} bytes, Ares {} bytes) in {}",
        native.len(),
        ares.len(),
        dir.display()
    );
}

fn cube(shell: Shell, translated: bool) -> Vec<u8> {
    let vertices = [
        [0, 0, 0],
        [10, 10, 0],
        [10, 0, 0],
        [0, 10, 0],
        [0, 0, 10],
        [10, 0, 10],
        [10, 10, 10],
        [0, 10, 10],
    ];
    let mut faces = vec![
        [0, 1, 2],
        [0, 3, 1],
        [4, 5, 6],
        [4, 6, 7],
        [0, 2, 5],
        [0, 5, 4],
        [2, 1, 6],
        [2, 6, 5],
        [1, 3, 7],
        [1, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    match shell {
        Shell::Outward => (),
        Shell::Inward | Shell::OpenInward => {
            if matches!(shell, Shell::OpenInward) {
                faces.pop();
            }
            for face in &mut faces {
                face.swap(1, 2);
            }
        }
        Shell::Mixed | Shell::MixedRepeatedIndex => {
            faces[2].swap(1, 2);
            if matches!(shell, Shell::MixedRepeatedIndex) {
                faces[11] = [3, 3, 4];
            }
        }
    }
    let mut model = String::from(
        r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources><object id="1" type="model" name="model"><mesh><vertices>"#,
    );
    for [x, y, z] in vertices {
        write!(model, r#"<vertex x="{x}" y="{y}" z="{z}"/>"#).unwrap();
    }
    model.push_str("</vertices><triangles>");
    for [v1, v2, v3] in faces {
        write!(model, r#"<triangle v1="{v1}" v2="{v2}" v3="{v3}"/>"#).unwrap();
    }
    let placement = if translated {
        r#" transform="1 0 0 0 1 0 0 0 1 10 0 0""#
    } else {
        ""
    };
    write!(model, r#"</triangles></mesh></object></resources><build><item objectid="1"{placement}/></build></model>"#).unwrap();
    geometry_3mf(&model)
}
