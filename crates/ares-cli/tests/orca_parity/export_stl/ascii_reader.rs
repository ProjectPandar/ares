use crate::runner::native_command::Command;
use std::{
    fs,
    path::{Path, PathBuf},
};

use super::write_native_presets;
use crate::{OrcaRunner, runner::repo_root};

type Facet = [[f32; 3]; 3];

#[test]
fn ascii_row8_loads_like_native() {
    for (case, input) in accepted_variants() {
        compare_export(&case, &input);
    }
}

#[test]
fn ascii_row8_nonstandard_real_file_matches_native() {
    let path = repo_root().join("OrcaSlicer/tests/data/test_stl/ASCII/20mmbox-nonstandard.stl");
    let input = fs::read(path).unwrap();
    compare_export("nonstandard", &input);
}

#[test]
fn ascii_row9_refuses_like_native() {
    for (case, input) in refused_variants() {
        compare_refusal(&case, &input);
    }
}

fn accepted_variants() -> Vec<(String, Vec<u8>)> {
    let facets = box_facets();
    let body = ascii_body(&facets);
    let base = format!("solid box\n{body}endsolid box\n");
    let mut variants: Vec<(String, Vec<u8>)> = Vec::new();
    for (name, normal) in [
        ("nan-normal", "nan nan nan"),
        ("inf-normal", "inf 0 0"),
        ("ind-normal", "-nan(ind) -nan(ind) -nan(ind)"),
        ("qnan-normal", "1.#QNAN 1.#QNAN 1.#QNAN"),
        ("junk-normal", "x y z"),
    ] {
        variants.push((
            name.to_owned(),
            base.replace("facet normal 0 0 0", &format!("facet normal {normal}"))
                .into_bytes(),
        ));
    }
    for (name, head, tail) in [
        (
            "latin1-name",
            b"solid K\xf6rper\n".as_slice(),
            b"endsolid box\n".as_slice(),
        ),
        (
            "latin1-end",
            b"solid box\n".as_slice(),
            b"endsolid K\xf6rper\n".as_slice(),
        ),
    ] {
        let mut bytes = head.to_vec();
        bytes.extend_from_slice(body.as_bytes());
        bytes.extend_from_slice(tail);
        variants.push((name.to_owned(), bytes));
    }
    variants.push((
        "no-endsolid".to_owned(),
        format!("solid box\n{body}").into_bytes(),
    ));
    variants.push((
        "no-solid".to_owned(),
        format!("{body}endsolid box\n").into_bytes(),
    ));
    variants.push(("no-markers".to_owned(), body.clone().into_bytes()));
    variants.push((
        "two-solids-no-end".to_owned(),
        format!("solid box\n{body}solid b\n{body}endsolid box\n").into_bytes(),
    ));
    let mut numbers = replace_once(&base, "vertex 20 20 20", "vertex +20. 2.E+01 0x1.4p4");
    numbers = replace_once(&numbers, "vertex 0 0 0", "vertex .0 0. -0");
    variants.push(("numbers".to_owned(), numbers.into_bytes()));
    variants.push((
        "one-line-vertices".to_owned(),
        base.replace("\n      vertex", " vertex").into_bytes(),
    ));
    let mut three = String::from("solid box\n");
    for facet in &facets {
        let text = ascii_facet(*facet);
        let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
        three.push_str(
            &collapsed
                .replace(" endloop", "\nendloop")
                .replace(" endfacet", "\nendfacet"),
        );
        three.push('\n');
    }
    three.push_str("endsolid box\n");
    variants.push(("three-lines".to_owned(), three.into_bytes()));
    variants.push((
        "trailing-text".to_owned(),
        format!("{base}exported by tool\n").into_bytes(),
    ));
    let truncated = &base.as_bytes()[..base.len() - 60];
    variants.push(("truncated".to_owned(), truncated.to_vec()));
    let loose = ascii_facet([[50.0, 50.0, 5.0], [57.0, 50.0, 5.0], [50.0, 58.0, 9.0]]);
    let mut truncated_facet = format!("solid box\n{body}").into_bytes();
    truncated_facet.extend_from_slice(&loose.as_bytes()[..70]);
    variants.push(("truncated-facet".to_owned(), truncated_facet));
    variants.push(("crlf".to_owned(), base.replace('\n', "\r\n").into_bytes()));
    let one_missing = format!(
        "{}{}",
        replace_once(&base, "    outer loop\n", ""),
        "exported by tool\n"
    );
    variants.push(("outer-missing-one".to_owned(), one_missing.into_bytes()));
    let all_missing = format!(
        "{}{}",
        base.replace("    outer loop\n", ""),
        "exported by tool\n".repeat(12)
    );
    variants.push(("outer-missing-all".to_owned(), all_missing.into_bytes()));
    variants.push((
        "outer-only".to_owned(),
        base.replace("    outer loop\n", "    outer\n").into_bytes(),
    ));
    variants.push((
        "nan-ind-vertex".to_owned(),
        replace_once(
            &base,
            "      vertex 0 0 0\n",
            "      vertex -nan(ind) -nan(ind) -nan(ind)\n",
        )
        .into_bytes(),
    ));
    let without_endsolid = base.strip_suffix("endsolid box\n").unwrap();
    let head = without_endsolid.strip_suffix("  endfacet\n").unwrap();
    for (name, tail) in [
        ("eof-endfacet-space", "  endfacet "),
        ("eof-endfacet-cr", "  endfacet\r"),
        ("eof-endfacet-done", "  endfacet done"),
    ] {
        variants.push((name.to_owned(), format!("{head}{tail}").into_bytes()));
    }
    let rotated: Vec<Facet> = box_facets()
        .into_iter()
        .map(|facet| facet.map(|point| [-point[2], point[1], point[0]]))
        .collect();
    let invalid_normal = replace_once(
        &format!("solid box\n{}endsolid box\n", ascii_body(&rotated)),
        "facet normal 0 0 0",
        "facet normal 1e- 0 0",
    );
    variants.push(("normal-1e-dash".to_owned(), invalid_normal.into_bytes()));
    variants
}

fn refused_variants() -> Vec<(String, Vec<u8>)> {
    let facets = box_facets();
    let body = ascii_body(&facets);
    let base = format!("solid box\n{body}endsolid box\n");
    vec![
        (
            "blank-space-lines".to_owned(),
            base.replace("endfacet\n", "endfacet\n        \n")
                .into_bytes(),
        ),
        (
            "long-comments".to_owned(),
            format!(
                "solid box\n{}endsolid box\n",
                body.replace("endfacet\n", &format!("endfacet {}\n", "c".repeat(120)))
            )
            .into_bytes(),
        ),
        (
            "very-long-name".to_owned(),
            format!("solid {}\n{body}endsolid box\n", "n".repeat(700)).into_bytes(),
        ),
        (
            "trailing-text-long".to_owned(),
            format!("{base}{}", "exported by tool\n".repeat(8)).into_bytes(),
        ),
        (
            "comma".to_owned(),
            replace_once(&base, "vertex 20 20 20", "vertex 20,0 20,0 20,0").into_bytes(),
        ),
        ("upper".to_owned(), base.to_ascii_uppercase().into_bytes()),
        (
            "comment-line".to_owned(),
            base.replace("solid box\n", "solid box\n# made by hand\n")
                .into_bytes(),
        ),
        (
            "eof-endfacet".to_owned(),
            base.strip_suffix("endsolid box\n")
                .unwrap()
                .strip_suffix("\n")
                .unwrap()
                .to_owned()
                .into_bytes(),
        ),
        (
            "glued-0endloop".to_owned(),
            replace_once(
                &base,
                "      vertex 0 0 0\n",
                "      vertex 0 20 0endloop\n",
            )
            .into_bytes(),
        ),
        (
            "infinit-vertex".to_owned(),
            replace_once(&base, "      vertex 0 0 0\n", "      vertex 0 0 infinit\n").into_bytes(),
        ),
    ]
}

fn compare_export(case: &str, input: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = prepare_case(runner.work_dir(), case, input);
    let args = ["--arrange", "0", "--orient", "0", "--export-stl"];
    let expected = run_side(&runner, &root, "native", &args);
    assert_eq!(
        expected.status.code(),
        Some(0),
        "Native {case}: {}",
        String::from_utf8_lossy(&expected.stderr)
    );
    let actual = run_side(&runner, &root, "ares", &args);
    assert_eq!(
        actual.status.code(),
        Some(0),
        "Ares {case}: {}",
        String::from_utf8_lossy(&actual.stderr)
    );
    let expected = fs::read(root.join("native/report/stl/obj_1_model.stl")).unwrap();
    let actual = fs::read(root.join("ares/report/stl/obj_1_model.stl")).unwrap();
    assert_eq!(actual.len(), expected.len(), "{case}");
    let mismatch = actual.iter().zip(&expected).position(|(a, b)| a != b);
    assert_eq!(mismatch, None, "{case}: first differing byte {mismatch:?}");
}

fn compare_refusal(case: &str, input: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = prepare_case(runner.work_dir(), case, input);
    let args = ["--arrange", "0", "--orient", "0", "--export-stl"];
    let native = run_side(&runner, &root, "native", &args);
    let ares = run_side(&runner, &root, "ares", &args);
    assert_eq!(native.status.code(), Some(250), "Native {case} admitted");
    assert_eq!(
        ares.status.code(),
        Some(250),
        "Ares {case} admitted: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert!(!root.join("ares/report/stl").exists(), "{case}");
}

fn prepare_case(root: &Path, case: &str, input: &[u8]) -> PathBuf {
    let dir = root.join(case);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("model.stl"), input).unwrap();
    write_native_presets(&dir);
    for side in ["native", "ares"] {
        fs::create_dir_all(dir.join(side).join("report")).unwrap();
    }
    dir
}

fn run_side(runner: &OrcaRunner, root: &Path, side: &str, args: &[&str]) -> std::process::Output {
    let dir = root.join(side);
    let bin = if side == "native" {
        runner.bin().as_path()
    } else {
        Path::new(env!("CARGO_BIN_EXE_ares"))
    };
    let mut command = Command::new(bin);
    if side == "native" {
        command
            .arg("--logfile")
            .arg(root.join(format!("{side}.log")));
    }
    command
        .current_dir(&dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(args)
        .args([
            "--outputdir",
            "report",
            "--load-settings",
            "../machine.json;../process.json",
            "--load-filaments",
            "../filament.json",
            "../model.stl",
        ])
        .output()
        .unwrap()
}

fn box_facets() -> Vec<Facet> {
    let mut vertices = [[0.0_f32; 3]; 8];
    for (slot, bits) in [
        [0, 0, 0],
        [1, 0, 0],
        [1, 1, 0],
        [0, 1, 0],
        [0, 0, 1],
        [1, 0, 1],
        [1, 1, 1],
        [0, 1, 1],
    ]
    .into_iter()
    .enumerate()
    {
        vertices[slot] = [
            bits[0] as f32 * 20.0,
            bits[1] as f32 * 20.0,
            bits[2] as f32 * 20.0,
        ];
    }
    const FACES: [[usize; 3]; 12] = [
        [0, 2, 3],
        [0, 3, 1],
        [4, 5, 7],
        [4, 7, 6],
        [0, 1, 5],
        [0, 5, 4],
        [2, 6, 7],
        [2, 7, 3],
        [0, 4, 6],
        [0, 6, 2],
        [1, 3, 7],
        [1, 7, 5],
    ];
    FACES.iter().map(|face| face.map(|i| vertices[i])).collect()
}

fn ascii_body(facets: &[Facet]) -> String {
    facets.iter().map(|facet| ascii_facet(*facet)).collect()
}

fn ascii_facet(facet: Facet) -> String {
    let mut text = String::from("  facet normal 0 0 0\n    outer loop\n");
    for point in facet {
        text.push_str(&format!(
            "      vertex {} {} {}\n",
            point[0], point[1], point[2]
        ));
    }
    text.push_str("    endloop\n  endfacet\n");
    text
}

fn replace_once(text: &str, from: &str, to: &str) -> String {
    text.replacen(from, to, 1)
}
