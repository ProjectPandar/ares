use super::{
    OrcaRunner, OsString, Path,
    direct_stl_print_vectors::{compare, rejects},
    fixture_inputs, fs, inventory, run,
};

#[test]
fn scalar_bool_omission_preserves_loaded_preset() {
    compare(&["--slice", "0"], "gcode_comments", "0", ";;;", &[]);
}

#[test]
fn bare_scalar_bool_before_input_matches_native() {
    compare(
        &["--slice", "0", "--gcode-comments"],
        "gcode_comments",
        "1",
        "gcode_comments;;;",
        &[],
    );
}

#[test]
fn attached_scalar_bool_matches_native() {
    compare(
        &["--gcode-comments=1", "--slice", "0"],
        "gcode_comments",
        "1",
        "gcode_comments;;;",
        &[],
    );
}

#[test]
fn attached_true_scalar_bool_matches_native() {
    compare(
        &["--gcode-comments=true", "--slice", "0"],
        "gcode_comments",
        "1",
        "gcode_comments;;;",
        &[],
    );
}

#[test]
fn attached_false_scalar_bool_matches_native() {
    compare(
        &["--gcode-comments=0", "--slice", "0"],
        "gcode_comments",
        "0",
        "gcode_comments;;;",
        &[],
    );
}

#[test]
fn repeated_scalar_bool_last_wins_matches_native() {
    compare(
        &["--gcode-comments=0", "--slice", "0", "--gcode-comments"],
        "gcode_comments",
        "1",
        "gcode_comments;;;",
        &[],
    );
}

#[test]
fn misspelled_scalar_bool_is_rejected_before_input_io() {
    rejects(
        &["--slice", "0", "--gcode-comments=treu", "missing.stl"],
        None,
    );
}

#[test]
fn bare_enable_support_with_detached_token_reports_missing_input_like_native() {
    rejects_missing_with_existing_stl(&[
        "--orient",
        "1",
        "--slice",
        "0",
        "--enable-support",
        "1",
        "--support-type",
        "tree(auto)",
    ]);
}

fn rejects_missing_with_existing_stl(actions: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let (settings, filament, input) = fixture_inputs(root);
    let argv = [
        "--outputdir",
        "out",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filament,
    ]
    .into_iter()
    .chain(actions.iter().copied())
    .map(OsString::from)
    .chain([input.into_os_string()])
    .collect::<Vec<_>>();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run(runner.bin(), root, "native", &argv);
    let result = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert!(
        !String::from_utf8_lossy(&result.stdout).contains("orientation"),
        "orientation leaked at {root:?}"
    );
    assert_missing_input_parity(root, &native, &result);
}

pub(super) fn assert_missing_input_parity(
    root: &Path,
    native: &std::process::Output,
    result: &std::process::Output,
) {
    let expected_exit = Some(if cfg!(unix) { 253 } else { -3 });
    assert_eq!(
        native.status.code(),
        expected_exit,
        "Native exit at {root:?}"
    );
    assert_eq!(
        result.status.code(),
        native.status.code(),
        "exit at {root:?}"
    );
    assert_eq!(result.stdout, native.stdout, "stdout at {root:?}");
    let native_stderr = normalize_missing_stderr(&native.stderr, root);
    let ares_stderr = normalize_missing_stderr(&result.stderr, root);
    assert!(
        native_stderr.starts_with("No such file: <CWD>/"),
        "unexpected Native stderr at {root:?}: {native_stderr:?}"
    );
    assert_eq!(ares_stderr, native_stderr, "stderr at {root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd/out")),
        inventory(&root.join("native/cwd/out")),
        "out inventory at {root:?}"
    );
    if cfg!(target_os = "linux") {
        assert_eq!(
            crate::native_wall_clock::result_comparison_bytes(
                &fs::read(root.join("ares/cwd/out/result.json")).unwrap()
            ),
            crate::native_wall_clock::result_comparison_bytes(
                &fs::read(root.join("native/cwd/out/result.json")).unwrap()
            ),
            "result.json at {root:?}"
        );
    }
}

fn normalize_missing_stderr(bytes: &[u8], root: &Path) -> String {
    let text = String::from_utf8_lossy(bytes).replace("\r\n", "\n");
    let root = root.to_str().unwrap();
    let mut normalized = text
        .lines()
        .map(|line| match line.strip_prefix("No such file: ") {
            Some(path) if path.starts_with(root) => match path.split_once("/cwd/") {
                Some((_, rest)) => format!("No such file: <CWD>/{rest}"),
                None => line.to_owned(),
            },
            _ => line.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("\n");
    if text.ends_with('\n') {
        normalized.push('\n');
    }
    normalized
}
