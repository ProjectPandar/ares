use std::{
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
};

use serde_json::Value;

use crate::runner::{OrcaRunner, repo_root, stages};

#[test]
fn miniis_inherited_legacy_anchor_matches_native_whole_file() {
    compare_stock([
        "Prusa MINIIS 0.25 nozzle.json",
        "0.12mm Standard @MINIIS.json",
        "Generic PLA @Prusa MINIIS 0.25.json",
    ]);
}

#[test]
fn mk4s_inherited_canonical_anchor_matches_native_whole_file() {
    compare_stock([
        "Prusa MK4S 0.4 nozzle.json",
        "0.20mm SPEED @MK4S 0.4.json",
        "Generic PLA @Prusa MK4S.json",
    ]);
}

#[test]
fn legacy_anchor_max_with_nonterminal_percent_matches_native() {
    compare_scalar(
        "sparse_infill_anchor_max",
        "3,5% suffix",
        "infill_anchor_max",
    );
}

#[test]
fn legacy_support_angle_with_float_suffix_matches_native() {
    compare_scalar("support_material_angle", "25,5", "support_angle");
}

#[test]
fn legacy_enforced_support_layers_with_integer_suffix_matches_native() {
    compare_scalar(
        "support_material_enforce_layers",
        "2 layers",
        "enforce_support_layers",
    );
}

#[test]
fn legacy_adaptive_infill_interior_density_with_percent_suffix_matches_native() {
    compare_scalar(
        "tpms_interior_density",
        "17.5% density",
        "adaptive_infill_interior_density",
    );
}

fn compare_stock([machine, process, filament]: [&str; 3]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let work = tempfile::Builder::new()
        .prefix("stock-infill-anchor-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap();
    let root = work.keep();
    let prusa = mirror_prusa(&root, process);
    let model = root.join("cube20.stl");
    fs::write(&model, cube20()).unwrap();
    let inputs = [
        prusa.join("machine").join(machine),
        prusa.join("process").join(process),
        prusa.join("filament").join(filament),
    ];
    let (native, ares) = slice_pair(
        &runner,
        inputs.each_ref().map(|p| p.as_path()),
        &model,
        &root,
    );
    compare_footer("infill_anchor", &native, &ares, &root);
    crate::golden::compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|error| panic!("{process}: {error}; {root:?}"));
}

fn mirror_prusa(root: &Path, process: &str) -> PathBuf {
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let mirror = root.join("profiles");
    let vendor = mirror.join("Prusa");
    fs::create_dir_all(vendor.join("process")).unwrap();
    for name in [
        "Prusa.json",
        "OrcaFilamentLibrary.json",
        "OrcaFilamentLibrary",
    ] {
        symlink(profiles.join(name), mirror.join(name)).unwrap();
    }
    for entry in fs::read_dir(profiles.join("Prusa")).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name() != "process" {
            symlink(entry.path(), vendor.join(entry.file_name())).unwrap();
        }
    }
    for entry in fs::read_dir(profiles.join("Prusa/process")).unwrap() {
        let entry = entry.unwrap();
        let path = vendor.join("process").join(entry.file_name());
        if entry.file_name() == process {
            let mut leaf: Value = serde_json::from_slice(&fs::read(entry.path()).unwrap()).unwrap();
            // Isolate the single-material slice from the prime tower; keep the inherited fields.
            leaf["enable_prime_tower"] = "0".into();
            fs::write(path, serde_json::to_vec(&leaf).unwrap()).unwrap();
        } else {
            symlink(entry.path(), path).unwrap();
        }
    }
    vendor
}

fn compare_scalar(alias: &str, value: &str, key: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("legacy-scalar-{alias}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let fixture = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let process = root.join("process.json");
    let mut fields: Value =
        serde_json::from_slice(&fs::read(fixture.join("process.json")).unwrap()).unwrap();
    let fields = fields.as_object_mut().unwrap();
    fields.remove(key);
    fields.insert(alias.into(), value.into());
    fs::write(&process, serde_json::to_vec(fields).unwrap()).unwrap();
    let (native, ares) = slice_pair(
        &runner,
        [
            &fixture.join("machine.json"),
            &process,
            &fixture.join("filament.json"),
        ],
        &fixture.join("cube10.stl"),
        &root,
    );
    compare_footer(key, &native, &ares, &root);
}

fn compare_footer(key: &str, native: &[u8], ares: &[u8], root: &Path) {
    let prefix = format!("; {key} = ");
    let footer = |bytes: &[u8]| {
        std::str::from_utf8(bytes)
            .unwrap()
            .lines()
            .find_map(|line| line.strip_prefix(&prefix))
            .unwrap_or_else(|| panic!("no {key} footer: {root:?}"))
            .to_owned()
    };
    assert_eq!(footer(native), footer(ares), "{key}: {root:?}");
}

fn slice_pair(
    runner: &OrcaRunner,
    [machine, process, filament]: [&Path; 3],
    model: &Path,
    root: &Path,
) -> (Vec<u8>, Vec<u8>) {
    let args = [
        "--slice".to_owned(),
        "1".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--load-settings".to_owned(),
        format!("{};{}", machine.display(), process.display()),
        "--load-filaments".to_owned(),
        filament.to_str().unwrap().to_owned(),
        model.to_str().unwrap().to_owned(),
    ];
    let [native, ares] = [
        ("native", runner.bin().as_path(), stages::Stage::Slice),
        (
            "ares",
            Path::new(env!("CARGO_BIN_EXE_ares")),
            stages::Stage::Application,
        ),
    ]
    .map(|(engine, bin, stage)| {
        let work = root.join(engine);
        fs::create_dir_all(work.join("out")).unwrap();
        stages::run_exact_with_env(bin, args.clone(), &[], stage, &work)
            .unwrap_or_else(|error| panic!("{engine}: {error}"));
        fs::read(work.join("out/plate_1.gcode")).unwrap_or_else(|error| panic!("{work:?}: {error}"))
    });
    (native, ares)
}

fn cube20() -> Vec<u8> {
    let vertices: [[f32; 3]; 8] = [
        [-10.0, -10.0, 0.0],
        [10.0, -10.0, 0.0],
        [10.0, 10.0, 0.0],
        [-10.0, 10.0, 0.0],
        [-10.0, -10.0, 20.0],
        [10.0, -10.0, 20.0],
        [10.0, 10.0, 20.0],
        [-10.0, 10.0, 20.0],
    ];
    let faces: [([usize; 4], [f32; 3]); 6] = [
        ([0, 3, 2, 1], [0.0, 0.0, -1.0]),
        ([4, 5, 6, 7], [0.0, 0.0, 1.0]),
        ([0, 1, 5, 4], [0.0, -1.0, 0.0]),
        ([1, 2, 6, 5], [1.0, 0.0, 0.0]),
        ([2, 3, 7, 6], [0.0, 1.0, 0.0]),
        ([3, 0, 4, 7], [-1.0, 0.0, 0.0]),
    ];
    let mut stl = b"Ares stock preset scan: 20 mm cube".to_vec();
    stl.resize(80, 0);
    stl.extend(12_u32.to_le_bytes());
    for ([a, b, c, d], normal) in faces {
        for [i, j, k] in [[a, b, c], [a, c, d]] {
            for coordinate in normal
                .into_iter()
                .chain(vertices[i])
                .chain(vertices[j])
                .chain(vertices[k])
            {
                stl.extend(coordinate.to_le_bytes());
            }
            stl.extend([0, 0]);
        }
    }
    stl
}
