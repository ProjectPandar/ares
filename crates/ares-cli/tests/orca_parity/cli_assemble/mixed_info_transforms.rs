use std::fs;

use super::route_harness::{assert_equal_outputs, parity_fixture, run_ares, run_native};
use crate::runner::OrcaRunner;

fn open_obj() -> Vec<u8> {
    let text = fs::read_to_string(parity_fixture("export-stl-direct/cube.obj")).unwrap();
    let mut lines: Vec<_> = text.lines().collect();
    lines.pop();
    let mut out = lines.join("\n");
    out.push('\n');
    out.into_bytes()
}

type Case = (
    &'static str,
    Vec<(&'static str, Vec<u8>)>,
    Vec<&'static str>,
);

fn check(runner: &OrcaRunner, root: &std::path::Path, args: &[&str]) {
    let (native_dir, ares_dir) = (root.join("native"), root.join("ares"));
    for dir in [&native_dir, &ares_dir] {
        fs::create_dir_all(dir).unwrap();
    }
    let native = run_native(runner, &native_dir, args);
    let ares = run_ares(&ares_dir, None, args);
    assert_equal_outputs(root.file_name().unwrap().to_str().unwrap(), &native, &ares);
}

#[test]
fn mixed_info_lists_apply_ordered_transforms_and_orient() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tmp = tempfile::Builder::new()
        .prefix("mixed-info-transforms-")
        .tempdir()
        .unwrap();
    let stl = fs::read(parity_fixture("cube10.stl")).unwrap();
    let obj = fs::read(parity_fixture("export-stl-direct/cube.obj")).unwrap();
    let amf = fs::read(parity_fixture("export-stl-direct/cube.amf")).unwrap();
    let plain = fs::read(parity_fixture("export-stl-plain-raw/plain.3mf")).unwrap();
    let saved = fs::read(parity_fixture("saved-painted/pshared.3mf")).unwrap();
    let open = open_obj();
    let cases: Vec<Case> = vec![
        (
            "stl-obj-rotate",
            vec![("a.stl", stl.clone()), ("b.obj", obj.clone())],
            vec!["--arrange", "0", "--rotate", "30", "--info"],
        ),
        (
            "obj-stl-rotate-x",
            vec![("a.obj", obj.clone()), ("b.stl", stl.clone())],
            vec!["--arrange", "0", "--rotate-x", "20", "--info"],
        ),
        (
            "obj-obj-scale",
            vec![("a.obj", obj.clone()), ("b.obj", obj.clone())],
            vec!["--arrange", "0", "--scale", "1.5", "--info"],
        ),
        (
            "stl-obj-orient",
            vec![("a.stl", stl.clone()), ("b.obj", obj.clone())],
            vec!["--arrange", "0", "--orient", "1", "--info"],
        ),
        (
            "obj-obj-repair",
            vec![("a.obj", open.clone()), ("b.obj", obj.clone())],
            vec!["--arrange", "0", "--repair", "--info"],
        ),
        (
            "plain-stl-rotate",
            vec![("a.3mf", plain), ("b.stl", stl.clone())],
            vec!["--arrange", "0", "--rotate", "30", "--info"],
        ),
        (
            "stl-plain-rotate",
            vec![
                ("a.stl", stl.clone()),
                (
                    "b.3mf",
                    fs::read(parity_fixture("export-stl-plain-raw/plain.3mf")).unwrap(),
                ),
            ],
            vec!["--arrange", "0", "--rotate", "30", "--info"],
        ),
        (
            "saved-stl-rotate",
            vec![("a.3mf", saved), ("b.stl", stl.clone())],
            vec!["--arrange", "0", "--rotate", "30", "--info"],
        ),
        (
            "stl-amf-scale",
            vec![("a.stl", stl), ("b.amf", amf)],
            vec!["--arrange", "0", "--scale", "1.5", "--info"],
        ),
    ];
    for (label, files, args) in cases {
        let root = tmp.path().join(label);
        let dir = root.join("in");
        fs::create_dir_all(&dir).unwrap();
        let mut paths = Vec::new();
        for (name, bytes) in files {
            let path = dir.join(name);
            fs::write(&path, bytes).unwrap();
            paths.push(path);
        }
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        let paths: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
        let mut full: Vec<&str> = args.iter().map(String::as_str).collect();
        full.extend(paths.iter().map(String::as_str));
        check(&runner, &root, &full);
    }
}
