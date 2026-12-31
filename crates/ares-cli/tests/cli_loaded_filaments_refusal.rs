use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::{Value, json};

fn filament_files(root: &Path) -> [PathBuf; 4] {
    let base: Value = serde_json::from_slice(
        &fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../tests/parity/direct-stl-process-compatibility/filament.json"),
        )
        .unwrap(),
    )
    .unwrap();
    std::array::from_fn(|index| {
        let mut value = base.clone();
        let name = format!("Synthetic filament {}", index + 1);
        value["name"] = json!(name.clone());
        value["filament_id"] = json!(format!("CLI_{}", index + 1));
        value["nozzle_temperature"] = json!([(210 + index * 10).to_string()]);
        let path = root.join(format!("filament-{}.json", index + 1));
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        path
    })
}

fn refuse(root: &Path, input: &Path, list: &str, expected: &str) {
    let out = root.join("out");
    let _ = fs::remove_dir_all(&out);
    let output = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(root)
        .args([
            "--slice",
            "1",
            "--outputdir",
            "out",
            "--load-filaments",
            list,
        ])
        .arg(input)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(String::from_utf8(output.stderr).unwrap(), expected);
    if out.exists() {
        assert_eq!(fs::read_dir(&out).unwrap().count(), 0);
    }
}

#[test]
fn loaded_filaments_more_than_one_extra_refused_without_output() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let files = filament_files(root);
    let input = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/type1-compacted-exit/x1c-two-slots.3mf");
    let list = |paths: &[&PathBuf]| {
        paths
            .iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>()
            .join(";")
    };
    let expected = "Error: loaded filament selection has 4 slots but the project embeds 2; load at most 3 files or add the filament to the project first\n";
    refuse(
        root,
        &input,
        &list(&[&files[0], &files[1], &files[2], &files[3]]),
        expected,
    );
    let sparse = "Error: loaded filament selection has 3 slots but the project embeds 2; load at most 3 files or add the filament to the project first\n";
    refuse(
        root,
        &input,
        &format!("{};;{}", files[0].display(), files[2].display()),
        sparse,
    );
}
