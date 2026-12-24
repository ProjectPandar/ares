//! `--orient 1` Native orientation table printed to stdout (`Orient.cpp:155-203`).

use std::{
    fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
    process::{Command, Output},
};

use serde_json::{Value, json};
use zip::{ZipWriter, write::SimpleFileOptions};

use crate::{artifacts, load_settings_cli::preset_files, runner::OrcaRunner};

fn stl(vertices: &[[i32; 3]], faces: &[[usize; 3]]) -> Vec<u8> {
    let mut text = String::from("solid synthetic\n");
    for face in faces {
        text.push_str("facet normal 0 0 0\nouter loop\n");
        for &index in face {
            let [x, y, z] = vertices[index];
            text.push_str(&format!("vertex {x} {y} {z}\n"));
        }
        text.push_str("endloop\nendfacet\n");
    }
    text.push_str("endsolid synthetic\n");
    text.into_bytes()
}

fn tetrahedron() -> Vec<u8> {
    stl(
        &[[0, 0, 0], [11, 0, 0], [1, 7, 0], [2, 1, 17]],
        &[[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]],
    )
}

fn box_mesh(origin: [i32; 3]) -> (Vec<[i32; 3]>, Vec<[usize; 3]>) {
    let [x, y, z] = origin;
    let vertices = vec![
        [x, y, z],
        [x + 10, y, z],
        [x + 10, y + 10, z],
        [x, y + 10, z],
        [x, y, z + 10],
        [x + 10, y, z + 10],
        [x + 10, y + 10, z + 10],
        [x, y + 10, z + 10],
    ];
    let faces = vec![
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    (vertices, faces)
}

fn box_stl() -> Vec<u8> {
    let (vertices, faces) = box_mesh([0, 0, 0]);
    stl(&vertices, &faces)
}

fn non_convex_stl() -> Vec<u8> {
    // L-shaped prism: the inner corner is a reflex edge.
    let vertices = vec![
        [0, 0, 0],
        [20, 0, 0],
        [20, 8, 0],
        [8, 8, 0],
        [8, 20, 0],
        [0, 20, 0],
        [0, 0, 12],
        [20, 0, 12],
        [20, 8, 12],
        [8, 8, 12],
        [8, 20, 12],
        [0, 20, 12],
    ];
    let faces = vec![
        [0, 1, 2],
        [0, 2, 3],
        [0, 3, 4],
        [0, 4, 5],
        [6, 8, 7],
        [6, 9, 8],
        [6, 10, 9],
        [6, 11, 10],
        [0, 7, 1],
        [0, 6, 7],
        [1, 8, 2],
        [1, 7, 8],
        [2, 9, 3],
        [2, 8, 9],
        [3, 10, 4],
        [3, 9, 10],
        [4, 11, 5],
        [4, 10, 11],
        [5, 6, 0],
        [5, 11, 6],
    ];
    stl(&vertices, &faces)
}

fn plain_3mf_two_objects() -> Vec<u8> {
    let (a_vertices, faces) = box_mesh([-60, -10, 0]);
    let (b_vertices, _) = box_mesh([20, 10, 0]);
    let vertices = |values: &[[i32; 3]]| -> String {
        values
            .iter()
            .map(|[x, y, z]| format!("<vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>"))
            .collect()
    };
    let triangles: String = faces
        .iter()
        .map(|[a, b, c]| format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>"))
        .collect();
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\
         <resources><object id=\"1\" name=\"box-a\"><mesh><vertices>{}</vertices><triangles>{triangles}</triangles></mesh></object>\
         <object id=\"2\" name=\"box-b\"><mesh><vertices>{}</vertices><triangles>{triangles}</triangles></mesh></object></resources>\
         <build><item objectid=\"1\"/><item objectid=\"2\"/></build></model>",
        vertices(&a_vertices),
        vertices(&b_vertices)
    );
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    zip.start_file("[Content_Types].xml", options).unwrap();
    zip.write_all(b"<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\" Extension=\"model\"/><Default ContentType=\"application/vnd.openxmlformats-package.relationships+xml\" Extension=\"rels\"/></Types>").unwrap();
    zip.start_file("_rels/.rels", options).unwrap();
    zip.write_all(b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/></Relationships>").unwrap();
    zip.start_file("3D/3dmodel.model", options).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    zip.finish().unwrap().into_inner()
}

fn case_root(label: &str) -> PathBuf {
    tempfile::Builder::new()
        .prefix(&format!("orientation-table-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn run(bin: &Path, root: &Path, engine: &str, args: &[String]) -> Output {
    let cwd = root.join(engine);
    fs::create_dir_all(cwd.join("out")).unwrap();
    Command::new(bin)
        .current_dir(cwd)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--debug", "0"])
        .args(args)
        .output()
        .unwrap()
}

fn compare(bin: &Path, root: &Path, args: &[String]) -> Output {
    let native = run(bin, root, "native", args);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", args);
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native {root:?}: {:?}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares {root:?}: {:?}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stdout, native.stdout, "stdout differs: {root:?}");
    assert_eq!(ares.status.code(), native.status.code());
    native
}

fn preset_args(root: &Path, wide: bool) -> Vec<String> {
    let presets = preset_files(root, "Creality", "Creality Ender-3 0.4 nozzle");
    if wide {
        let mut machine: Value = serde_json::from_slice(&fs::read(&presets[0]).unwrap()).unwrap();
        machine["printable_area"] = json!(["-110x-110", "110x-110", "110x110", "-110x110"]);
        fs::write(&presets[0], serde_json::to_vec_pretty(&machine).unwrap()).unwrap();
    }
    vec![
        "--load-settings".into(),
        format!("{};{}", presets[0], presets[1]),
        "--load-filaments".into(),
        presets[2].clone(),
    ]
}

#[test]
fn orient_table_matches_native_for_stl_and_two_object_cases() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let cases: Vec<(&str, Vec<u8>, bool)> = vec![
        ("box", box_stl(), true),
        ("nonconvex", non_convex_stl(), true),
        ("tetra", tetrahedron(), true),
    ];
    for (name, bytes, wide) in cases {
        let root = case_root(name);
        fs::write(root.join("model.stl"), bytes).unwrap();
        let mut args = vec![
            "--orient".into(),
            "1".into(),
            "--slice".into(),
            "0".into(),
            "--arrange".into(),
            "0".into(),
            "--outputdir".into(),
            "out".into(),
        ];
        args.extend(preset_args(&root, wide));
        args.push(root.join("model.stl").to_string_lossy().into_owned());
        compare(runner.bin(), &root, &args);
    }
    // Two STL inputs.
    let root = case_root("two-stl");
    fs::write(root.join("a.stl"), tetrahedron()).unwrap();
    fs::write(root.join("b.stl"), non_convex_stl()).unwrap();
    let mut args = vec![
        "--orient".into(),
        "1".into(),
        "--slice".into(),
        "0".into(),
        "--arrange".into(),
        "1".into(),
        "--outputdir".into(),
        "out".into(),
    ];
    args.extend(preset_args(&root, false));
    args.extend([
        root.join("a.stl").to_string_lossy().into_owned(),
        root.join("b.stl").to_string_lossy().into_owned(),
    ]);
    compare(runner.bin(), &root, &args);
    // Plain 3MF with two objects.
    let root = case_root("two-object-3mf");
    fs::write(root.join("two.3mf"), plain_3mf_two_objects()).unwrap();
    let mut args = vec![
        "--orient".into(),
        "1".into(),
        "--slice".into(),
        "0".into(),
        "--arrange".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
    ];
    args.extend(preset_args(&root, true));
    args.push(root.join("two.3mf").to_string_lossy().into_owned());
    compare(runner.bin(), &root, &args);
}

#[test]
fn orient_table_matches_native_with_info_and_export_stl() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("info-export");
    fs::write(root.join("model.stl"), tetrahedron()).unwrap();
    compare(
        runner.bin(),
        &root,
        &[
            "--orient".into(),
            "1".into(),
            "--info".into(),
            root.join("model.stl").to_string_lossy().into_owned(),
        ],
    );
    let root = case_root("export-stl");
    fs::write(root.join("model.stl"), tetrahedron()).unwrap();
    compare(
        runner.bin(),
        &root,
        &[
            "--orient".into(),
            "1".into(),
            "--export-stl".into(),
            "--outputdir".into(),
            "out".into(),
            root.join("model.stl").to_string_lossy().into_owned(),
        ],
    );
    let root = case_root("info-export-stl");
    fs::write(root.join("model.stl"), tetrahedron()).unwrap();
    compare(
        runner.bin(),
        &root,
        &[
            "--orient".into(),
            "1".into(),
            "--info".into(),
            "--export-stl".into(),
            "--outputdir".into(),
            "out".into(),
            root.join("model.stl").to_string_lossy().into_owned(),
        ],
    );
    let root = case_root("info-nonconvex");
    fs::write(root.join("model.stl"), non_convex_stl()).unwrap();
    compare(
        runner.bin(),
        &root,
        &[
            "--orient".into(),
            "1".into(),
            "--info".into(),
            root.join("model.stl").to_string_lossy().into_owned(),
        ],
    );
    let root = case_root("info-two-stl");
    fs::write(root.join("a.stl"), tetrahedron()).unwrap();
    fs::write(root.join("b.stl"), non_convex_stl()).unwrap();
    compare(
        runner.bin(),
        &root,
        &[
            "--orient".into(),
            "1".into(),
            "--info".into(),
            root.join("a.stl").to_string_lossy().into_owned(),
            root.join("b.stl").to_string_lossy().into_owned(),
        ],
    );
    let root = case_root("two-object-info-export");
    fs::write(root.join("two.3mf"), plain_3mf_two_objects()).unwrap();
    let input = root.join("two.3mf").to_string_lossy().into_owned();
    compare(
        runner.bin(),
        &root,
        &[
            "--orient".into(),
            "1".into(),
            "--info".into(),
            input.clone(),
        ],
    );
    compare(
        runner.bin(),
        &root,
        &[
            "--orient".into(),
            "1".into(),
            "--export-stl".into(),
            "--outputdir".into(),
            "out".into(),
            input,
        ],
    );
}
