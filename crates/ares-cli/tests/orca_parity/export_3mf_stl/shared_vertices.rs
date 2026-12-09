use std::{fs, path::Path};

use super::{ARCHIVE, archive_members, run_export};
use crate::{OrcaRunner, load_settings_cli::preset_files, runner::repo_root};

#[test]
fn direct_stl_arrange_keeps_separate_vertex_fans() {
    compare("tests/parity/arrange-hull/duplicate-minimal.stl");
}

#[test]
fn direct_stl_arrange_preserves_tetrahedron_vertices() {
    compare("tests/parity/irregular-tetrahedron.stl");
}

#[derive(Debug, PartialEq)]
struct Placement {
    transform: String,
    printable: String,
    plate_instances: Vec<String>,
}

fn comparison(path: &Path) -> (Placement, String) {
    let members = archive_members(path);
    let text = |find: fn(&str) -> bool| {
        let (_, bytes) = members.iter().find(|(name, _)| find(name)).unwrap();
        std::str::from_utf8(bytes).unwrap()
    };
    let model = text(|name| name == "3D/3dmodel.model");
    let item = model
        .split_once("<item ")
        .unwrap()
        .1
        .split_once("/>")
        .unwrap()
        .0;
    let attr = |name: &str| {
        item.split_once(&format!(" {name}=\""))
            .unwrap()
            .1
            .split_once('"')
            .unwrap()
            .0
            .to_owned()
    };
    let metadata = text(|name| name == "Metadata/model_settings.config");
    let plate_instances = metadata
        .split("<model_instance>")
        .skip(1)
        .map(|part| part.split_once("</model_instance>").unwrap().0.to_owned())
        .collect();
    let resource = text(|name| name.starts_with("3D/Objects/") && name.ends_with(".model"));
    let mesh = resource
        .split_once("<mesh>")
        .unwrap()
        .1
        .split_once("</mesh>")
        .unwrap()
        .0;
    (
        Placement {
            transform: attr("transform"),
            printable: attr("printable"),
            plate_instances,
        },
        mesh.to_owned(),
    )
}

fn compare(fixture: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let presets = preset_files(root, "BBL", "Bambu Lab X1 Carbon 0.4 nozzle");
    let settings = presets[..2].join(";");
    let source = repo_root().join(fixture);
    let model = source.file_name().unwrap().to_str().unwrap();
    let args = [
        "--load-settings",
        &settings,
        "--load-filaments",
        &presets[2],
        "--arrange",
        "1",
        "--export-3mf",
        ARCHIVE,
        model,
    ];
    let native = root.join("native");
    let ares = root.join("ares");
    for dir in [&native, &ares] {
        fs::create_dir(dir).unwrap();
        fs::copy(&source, dir.join(model)).unwrap();
    }
    run_export(runner.bin(), &native, &args);
    run_export(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &args);
    let (expected_placement, expected_mesh) = comparison(&native.join(ARCHIVE));
    let (actual_placement, actual_mesh) = comparison(&ares.join(ARCHIVE));
    assert!(
        actual_placement == expected_placement && actual_mesh == expected_mesh,
        "{fixture}: Ares {actual_placement:?}, Native {expected_placement:?}; indexed mesh matches={}",
        actual_mesh == expected_mesh
    );
}
