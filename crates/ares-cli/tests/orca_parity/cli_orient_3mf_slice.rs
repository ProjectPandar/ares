#![cfg(target_os = "linux")]
//! `--orient` on a plain or non-Bambu 3MF with `--slice`: every loaded object is
//! oriented whatever the input type (`OrcaSlicer.cpp:4987-4996,5270-5285`).

use std::{
    fs,
    io::{Cursor, Write},
    path::Path,
    process::Command,
};

use super::{cli_non_bbl_3mf::without_generator_tags, export_stl::write_native_presets};
use crate::{
    load_settings_cli::banner_normalized, native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

#[test]
fn plain_3mf_orient_on_slice_with_loaded_presets_matches_native() {
    check(Input::Plain, "plain-orient-on", &["--orient", "1"], true);
}

#[test]
fn plain_3mf_orient_off_on_slice_with_loaded_presets_matches_native() {
    check(Input::Plain, "plain-orient-off", &["--orient", "0"], true);
}

#[test]
fn non_bambu_3mf_orient_on_slice_matches_native() {
    let args = ["--orient", "1", "--arrange", "0"];
    check(Input::NonBambu, "non-bambu-orient-on", &args, false);
}

#[test]
fn non_bambu_3mf_orient_off_on_slice_matches_native() {
    let args = ["--orient", "0", "--arrange", "0"];
    check(Input::NonBambu, "non-bambu-orient-off", &args, false);
}

#[derive(Clone, Copy)]
enum Input {
    Plain,
    NonBambu,
}

fn check(input: Input, label: &str, orient: &[&str], presets: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join(label);
    fs::create_dir_all(&root).unwrap();
    write_native_presets(&root);
    let model = root.join("model.3mf");
    fs::write(&model, input_bytes(&runner, &root, input)).unwrap();
    let mut args: Vec<String> = orient.iter().map(|arg| (*arg).to_owned()).collect();
    if presets {
        args.extend(preset_args(&root));
    }
    args.extend(["--slice", "1", "--outputdir", "out"].map(str::to_owned));
    args.push(model.to_str().unwrap().to_owned());
    let native = slice(runner.bin(), &root.join("native"), &args);
    let ares = slice(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root.join("ares"),
        &args,
    );
    assert_eq!(ares.0, native.0, "exit code at {root:?}");
    assert_eq!(native.0, Some(0), "Native exit at {root:?}");
    assert!(
        result_comparison_bytes(&ares.1) == result_comparison_bytes(&native.1),
        "result.json at {root:?}"
    );
    assert!(ares.2 == native.2, "G-code at {root:?}");
    assert_eq!(ares.3, native.3, "stdout at {root:?}");
}

fn input_bytes(runner: &OrcaRunner, root: &Path, input: Input) -> Vec<u8> {
    let plain = prism_3mf();
    if let Input::Plain = input {
        return plain;
    }
    // The non-Bambu input is the prism saved by Native with its generator tags replaced.
    let source = root.join("source");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("prism.3mf"), plain).unwrap();
    let result = crate::runner::native_command::output(
        Command::new(runner.bin())
            .current_dir(&source)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(preset_args(root))
            .args(["--arrange", "1", "--export-3mf", "saved.3mf", "prism.3mf"]),
    );
    assert!(result.status.success(), "Native save at {source:?}");
    without_generator_tags(&fs::read(source.join("saved.3mf")).unwrap())
}

fn preset_args(root: &Path) -> [String; 4] {
    let path = |name: &str| root.join(name).to_str().unwrap().to_owned();
    [
        "--load-settings".to_owned(),
        format!("{};{}", path("machine.json"), path("process.json")),
        "--load-filaments".to_owned(),
        path("filament.json"),
    ]
}

/// Exit code, `result.json`, banner-normalised `plate_1.gcode`, stdout.
fn slice(bin: &Path, cwd: &Path, args: &[String]) -> (Option<i32>, Vec<u8>, Vec<u8>, String) {
    fs::create_dir_all(cwd.join("out")).unwrap();
    let result = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(args),
    );
    fs::write(cwd.join("stderr"), &result.stderr).unwrap();
    let read = |name: &str| fs::read(cwd.join("out").join(name)).unwrap_or_default();
    (
        result.status.code(),
        read("result.json"),
        banner_normalized(&read("plate_1.gcode")),
        String::from_utf8(result.stdout).unwrap(),
    )
}

/// A plain 3MF holding a right triangular prism (legs 30 x 10, 20 tall) that
/// stands on a triangular end. Its largest face, the hypotenuse face, is the
/// only best orientation.
pub(super) fn prism_3mf() -> Vec<u8> {
    const VERTICES: [[u32; 3]; 6] = [
        [0, 0, 0],
        [30, 0, 0],
        [0, 10, 0],
        [0, 0, 20],
        [30, 0, 20],
        [0, 10, 20],
    ];
    const TRIANGLES: [[u32; 3]; 8] = [
        [0, 2, 1],
        [3, 4, 5],
        [0, 1, 4],
        [0, 4, 3],
        [1, 2, 5],
        [1, 5, 4],
        [2, 0, 3],
        [2, 3, 5],
    ];
    let vertices: String = VERTICES
        .iter()
        .map(|[x, y, z]| format!("<vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>"))
        .collect();
    let triangles: String = TRIANGLES
        .iter()
        .map(|[a, b, c]| format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>"))
        .collect();
    let model = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><model unit=\"millimeter\" xml:lang=\"en-US\" \
         xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\"><resources>\
         <object id=\"1\" name=\"prism\"><mesh><vertices>{vertices}</vertices>\
         <triangles>{triangles}</triangles></mesh></object></resources>\
         <build><item objectid=\"1\"/></build></model>"
    );
    let members = [
        (
            "[Content_Types].xml",
            "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
             <Default ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\" Extension=\"model\"/>\
             <Default ContentType=\"application/vnd.openxmlformats-package.relationships+xml\" Extension=\"rels\"/></Types>",
        ),
        (
            "_rels/.rels",
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
             <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
             <Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" \
             Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/></Relationships>",
        ),
        ("3D/3dmodel.model", model.as_str()),
    ];
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in members {
        archive
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        archive.write_all(content.as_bytes()).unwrap();
    }
    archive.finish().unwrap().into_inner()
}
