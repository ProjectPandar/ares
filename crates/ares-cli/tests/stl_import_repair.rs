use std::{
    fs::{self, File},
    path::PathBuf,
    process::Command,
};

use ares_core::load_model;
use serde_json::json;
use sha2::{Digest, Sha256};

#[path = "../../../tests/support/native_environment.rs"]
mod native_environment;
#[path = "support/orca_job_appdir.rs"]
mod orca_job_appdir;

type Facet = [[f32; 3]; 3];

#[test]
fn outward_ascii_import_matches_native() {
    compare_import("outward-ascii");
}

#[test]
fn outward_binary_import_matches_native() {
    compare_import("outward-binary");
}

#[test]
fn inward_ascii_import_matches_native() {
    compare_import("inward-ascii");
}

#[test]
fn inward_binary_import_matches_native() {
    compare_import("inward-binary");
}

#[test]
fn wrong_authored_ascii_import_matches_native() {
    compare_import("wrong-authored-ascii");
}

#[test]
fn wrong_authored_binary_import_matches_native() {
    compare_import("wrong-authored-binary");
}

#[test]
fn disconnected_inward_component_matches_native() {
    compare_import("disconnected-inward");
}

#[test]
fn disconnected_opposite_seed_matches_native() {
    compare_import("disconnected-opposite");
}

#[test]
fn disconnected_scaled_seed_matches_native() {
    compare_import("disconnected-scaled");
}

#[test]
fn disconnected_zero_seed_matches_native() {
    compare_import("disconnected-zero");
}

#[test]
fn seed_epsilon_below_matches_native() {
    compare_import("epsilon-below");
}

#[test]
fn seed_epsilon_above_matches_native() {
    compare_import("epsilon-above");
}

#[test]
fn seed_epsilon_exact_is_not_backwards_like_native() {
    compare_import("epsilon-exact");
}

#[test]
fn seed_epsilon_adjacent_below_is_backwards_like_native() {
    compare_import("epsilon-adjacent-below");
}

#[test]
fn contradiction_rolls_back_prior_component_like_native() {
    compare_import("contradiction-rollback");
}

#[test]
fn signed_zero_and_permuted_facets_match_native() {
    compare_import("signed-zero-permuted");
}

#[test]
fn translated_near_cancelling_volume_matches_native() {
    compare_import("float-volume");
}

#[test]
fn closed_remainder_with_isolated_facet_matches_native() {
    // OrcaSlicer v2.5.0: TriangleMesh.cpp:139–145 calls the zero-neighbor
    // removal pass in deps_src/admesh/connect.cpp:640–650.
    compare_import("excluded-open");
}

#[test]
fn excluded_domains_preserve_all_original_facets() {
    for case in ["excluded-degenerate", "excluded-high-valence"] {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/parity/stl-closed-import-repair")
            .join(format!("{case}.stl"));
        let input = fs::read(path).unwrap();
        let expected = raw_binary_facets(&input);
        let model = load_model(&input).unwrap();
        let actual: Vec<Facet> = model
            .triangles()
            .iter()
            .map(|triangle| triangle.vertices().map(|point| [point.x, point.y, point.z]))
            .collect();
        assert_eq!(
            actual, expected,
            "excluded domain was partially repaired: {case}"
        );
    }
}

#[test]
fn repeated_corner_only_mesh_fails_to_load() {
    // Every facet collapsed to a repeated corner: removal leaves no remainder.
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/parity/cube10.stl");
    let mut input = fs::read(path).unwrap();
    let count = u32::from_le_bytes(input[80..84].try_into().unwrap()) as usize;
    for facet in 0..count {
        let base = 84 + facet * 50;
        let second = input[base + 24..base + 36].to_vec();
        input[base + 36..base + 48].copy_from_slice(&second);
    }
    let error = load_model(&input).unwrap_err();
    assert!(error.to_string().contains("degenerate"), "{error}");
}

#[test]
fn repeated_corner_with_unrepairable_remainder_fails_to_load() {
    // The excluded-degenerate remainder plus one repeated-corner facet.
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/stl-closed-import-repair/excluded-degenerate.stl");
    let mut input = fs::read(path).unwrap();
    let count = u32::from_le_bytes(input[80..84].try_into().unwrap()) + 1;
    input[80..84].copy_from_slice(&count.to_le_bytes());
    input.extend_from_slice(&[0u8; 12]);
    for coordinate in [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0] {
        input.extend_from_slice(&coordinate.to_le_bytes());
    }
    input.extend_from_slice(&[0u8; 2]);
    let error = load_model(&input).unwrap_err();
    assert!(error.to_string().contains("degenerate"), "{error}");
}

fn compare_import(case: &str) {
    let Some(native) = native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    let root = PathBuf::from(
        std::env::var_os("ARES_PARITY_ARTIFACT_ROOT")
            .expect("set ARES_PARITY_ARTIFACT_ROOT to an external directory"),
    );
    assert!(root.is_absolute());
    fs::create_dir_all(&root).unwrap();
    let directory = tempfile::Builder::new()
        .prefix(&format!("stl-import-{case}-"))
        .tempdir_in(root)
        .unwrap()
        .keep();
    eprintln!("STL import artifacts: {}", directory.display());
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/stl-closed-import-repair")
        .join(format!("{case}.stl"));
    let input = fs::read(fixture).unwrap();
    let input_path = directory.join(format!("{case}.stl"));
    fs::write(&input_path, &input).unwrap();
    let exported = directory.join("exported");
    let output = directory.join("output");
    fs::create_dir(&exported).unwrap();
    fs::create_dir(&output).unwrap();
    let appdir = orca_job_appdir::job_appdir(directory.join("AppDir"));
    let mut command = Command::new(&native);
    command
        .args(["--debug", "5", "--datadir"])
        .arg(directory.join("data"))
        .args(["--arrange", "0", "--export-stls"])
        .arg(&exported)
        .arg("--outputdir")
        .arg(&output)
        .arg(&input_path)
        .env("ORCA_JOB_APPDIR", &appdir)
        .env("OMP_NUM_THREADS", "1")
        .env("OPENBLAS_NUM_THREADS", "1")
        .current_dir(&directory)
        .stdout(File::create(directory.join("native.stdout")).unwrap())
        .stderr(File::create(directory.join("native.stderr")).unwrap());
    fs::write(
        directory.join("command.json"),
        serde_json::to_vec_pretty(&json!({
            "program": native,
            "argv": command.get_args().map(|arg| arg.to_string_lossy()).collect::<Vec<_>>(),
            "cwd": directory,
            "environment": {"ORCA_JOB_APPDIR": appdir, "OMP_NUM_THREADS": "1", "OPENBLAS_NUM_THREADS": "1"},
            "input_sha256": Sha256::digest(&input).iter().map(|byte| format!("{byte:02x}")).collect::<String>(),
        }))
        .unwrap(),
    )
    .unwrap();
    let status = command.status().unwrap();
    fs::write(
        directory.join("native-status.json"),
        serde_json::to_vec_pretty(
            &json!({"exit_code": status.code(), "status": status.to_string()}),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(status.success(), "Native STL export failed: {status}");
    let native_bytes = fs::read(exported.join(format!("obj_1_{case}.stl"))).unwrap();
    let expected = raw_binary_facets(&native_bytes);
    let model = load_model(&input).unwrap();
    let actual: Vec<Facet> = model
        .triangles()
        .iter()
        .map(|triangle| triangle.vertices().map(|point| [point.x, point.y, point.z]))
        .collect();
    fs::write(
        directory.join("comparison.json"),
        serde_json::to_vec_pretty(&json!({
            "case": case,
            "comparator": "exact ordered raw facet vertices, no sorting or transforms",
            "native_export_sha256": Sha256::digest(&native_bytes).iter().map(|byte| format!("{byte:02x}")).collect::<String>(),
            "expected_native_facets": expected,
            "actual_ares_facets": actual,
            "equal": actual == expected,
            "scope": "public load_model geometry; no slicing or G-code parity claim",
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(actual, expected, "STL import differs for {case}");
}

fn raw_binary_facets(input: &[u8]) -> Vec<Facet> {
    assert!(input.len() >= 84, "Native export is not a binary STL");
    let count = usize::try_from(u32::from_le_bytes(input[80..84].try_into().unwrap())).unwrap();
    assert_eq!(input.len(), 84 + count * 50);
    input[84..]
        .as_chunks::<50>()
        .0
        .iter()
        .map(|facet| {
            std::array::from_fn(|vertex| {
                std::array::from_fn(|axis| {
                    let offset = 12 + vertex * 12 + axis * 4;
                    f32::from_le_bytes(facet[offset..offset + 4].try_into().unwrap())
                })
            })
        })
        .collect()
}
