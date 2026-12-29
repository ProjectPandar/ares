use std::fs;

#[path = "obj_import/fixture.rs"]
mod fixture;
#[path = "obj_import/harness.rs"]
mod harness;
#[path = "obj_import/numbers.rs"]
mod numbers;
#[path = "obj_import/rework.rs"]
mod rework;

use harness::{
    Harness, assemble_args, compare_failure, compare_success, harness, positional_assemble_args,
    slice_args, stage_files,
};

fn positional(
    harness: &Harness,
    label: &str,
    filename: &str,
    input: &[u8],
    files: &[(&str, &[u8])],
) {
    let mut bytes = vec![(filename, input)];
    bytes.extend_from_slice(files);
    let input_path = std::path::PathBuf::from(filename);
    let stage = |cwd: &std::path::Path| {
        for (name, contents) in &bytes {
            let path = cwd.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, contents).unwrap();
        }
    };
    let native = slice_args(harness, &input_path, true);
    let ares = slice_args(harness, &input_path, false);
    compare_success(harness, label, &native, &ares, &stage);
}

fn assemble(harness: &Harness, label: &str, path: &str, input: &[u8], files: &[(&str, &[u8])]) {
    let list = fixture::assemble_list(path);
    let mut bytes = vec![(path, input), ("list.json", list.as_slice())];
    bytes.extend_from_slice(files);
    let native = assemble_args(harness, "list.json", true, true);
    let ares = assemble_args(harness, "list.json", false, true);
    compare_success(harness, label, &native, &ares, &|cwd| {
        stage_files(cwd, &bytes);
    });
}

#[test]
fn positional_obj_colours_materials_and_uvs_match_native_gcode() {
    let harness = harness("positional");
    positional(
        &harness,
        "vcolor",
        "cube_vcolor.obj",
        &fixture::vertex_colors(),
        &[],
    );
    positional(
        &harness,
        "mtl",
        "cube_mtl.obj",
        &fixture::mtl_obj(),
        &[("cube.mtl", fixture::mtl())],
    );
    positional(
        &harness,
        "uv-normals",
        "cube_uv.obj",
        &fixture::uv_normals_obj(),
        &[("cube.mtl", fixture::mtl())],
    );
    positional(
        &harness,
        "malformed-mtl",
        "cube_bad.obj",
        &fixture::malformed_mtl_obj(),
        &[("bad.mtl", fixture::malformed_mtl())],
    );
}

#[test]
fn assemble_list_obj_colours_match_native_gcode() {
    let harness = harness("assemble");
    assemble(&harness, "plain", "cube.obj", &fixture::plain(), &[]);
    assemble(
        &harness,
        "vcolor",
        "cube_vcolor.obj",
        &fixture::vertex_colors(),
        &[],
    );
    assemble(
        &harness,
        "mtl",
        "cube_mtl.obj",
        &fixture::mtl_obj(),
        &[("cube.mtl", fixture::mtl())],
    );
    assemble(
        &harness,
        "malformed-mtl",
        "cube_bad.obj",
        &fixture::malformed_mtl_obj(),
        &[("bad.mtl", fixture::malformed_mtl())],
    );
}

#[test]
fn assemble_list_obj_lost_material_matches_native_failure() {
    let harness = harness("lost");
    let list = fixture::assemble_list("cube_lost.obj");
    let native = assemble_args(&harness, "list.json", true, true);
    let ares = assemble_args(&harness, "list.json", false, true);
    compare_failure(&harness, "lost-material", 250, (&native, &ares), &|cwd| {
        stage_files(
            cwd,
            &[
                ("cube_lost.obj", &fixture::lost_material_obj()),
                ("cube.mtl", fixture::mtl()),
                ("list.json", &list),
            ],
        );
    });
}

#[test]
fn assemble_list_coloured_obj_requires_filament_configuration() {
    let harness = harness("filament-errors");
    let list = fixture::assemble_list("cube_vcolor.obj");
    let native = assemble_args(&harness, "list.json", true, false);
    let ares = assemble_args(&harness, "list.json", false, false);
    compare_failure(
        &harness,
        "missing-filaments",
        254,
        (&native, &ares),
        &|cwd| {
            stage_files(
                cwd,
                &[
                    ("cube_vcolor.obj", &fixture::vertex_colors()),
                    ("list.json", &list),
                ],
            );
        },
    );
    let native = vec![
        "--outputdir",
        "out",
        "--slice",
        "0",
        "--load-settings",
        &harness.settings,
        "--load-filaments",
        &harness.filaments,
        "--filament-colour=#112233",
        "--load-assemble-list",
        "list.json",
    ]
    .into_iter()
    .map(Into::into)
    .collect::<Vec<std::ffi::OsString>>();
    let ares = vec![
        "--outputdir",
        "out",
        "--slice",
        "0",
        "--load-settings",
        &harness.settings,
        "--load-filaments",
        &harness.filaments,
        "--filament-colour=#112233",
        "--load-assemble-list",
        "list.json",
    ]
    .into_iter()
    .map(Into::into)
    .collect::<Vec<std::ffi::OsString>>();
    compare_failure(&harness, "filament-colour", 254, (&native, &ares), &|cwd| {
        stage_files(
            cwd,
            &[
                ("cube_vcolor.obj", &fixture::vertex_colors()),
                ("list.json", &list),
            ],
        );
    });
}

#[test]
fn positional_assemble_obj_matches_native_gcode() {
    let harness = harness("positional-assemble");
    for (label, filename, input, files) in [
        ("plain", "cube.obj", fixture::plain(), Vec::new()),
        (
            "mtl",
            "cube_mtl.obj",
            fixture::mtl_obj(),
            vec![("cube.mtl", fixture::mtl())],
        ),
        (
            "vcolor",
            "cube_vcolor.obj",
            fixture::vertex_colors(),
            Vec::new(),
        ),
    ] {
        let input_path = std::path::PathBuf::from(filename);
        let stage = |cwd: &std::path::Path| {
            fs::write(cwd.join(filename), &input).unwrap();
            stage_files(cwd, &files);
        };
        let native = positional_assemble_args(&harness, &input_path, true);
        let ares = positional_assemble_args(&harness, &input_path, false);
        compare_success(&harness, label, &native, &ares, &stage);
    }
}
