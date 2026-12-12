use super::direct_stl_print_vectors::compare;
use super::{OrcaRunner, Path, fixture_arguments, fs, inventory, run};

const DIRTY: &str = ";filament_type;filament_type;";

#[test]
fn strings_omission_preserves_loaded_presets() {
    compare(&["--slice", "0"], "filament_type", "PLA;PLA", ";;;", &[]);
}

#[test]
fn single_strings_argument_matches_native() {
    compare(
        &["--filament-type=PETG", "--slice", "0"],
        "filament_type",
        "PETG",
        DIRTY,
        &[],
    );
}

#[test]
fn semicolon_strings_vector_matches_native() {
    compare(
        &["--filament-type=PETG;ABS", "--slice", "0"],
        "filament_type",
        "PETG;ABS",
        DIRTY,
        &[],
    );
}

#[test]
fn quoted_semicolon_strings_matches_native() {
    compare(
        &["--filament-type=\"PETG;ABS\"", "--slice", "0"],
        "filament_type",
        "\"PETG;ABS\"",
        DIRTY,
        &[],
    );
}

#[test]
fn quoted_space_strings_matches_native() {
    compare(
        &["--filament-type=\"P ETG\"", "--slice", "0"],
        "filament_type",
        "\"P ETG\"",
        DIRTY,
        &[],
    );
}

#[test]
fn quoted_quote_escape_strings_matches_native() {
    compare(
        &["--filament-type=\"a\\\"b\"", "--slice", "0"],
        "filament_type",
        "\"a\\\"b\"",
        DIRTY,
        &[],
    );
}

#[test]
fn quoted_newline_escape_strings_matches_native() {
    compare(
        &["--filament-type=\"a\\nb\"", "--slice", "0"],
        "filament_type",
        "\"a\\nb\"",
        DIRTY,
        &[],
    );
}

#[test]
fn quoted_tab_escape_reads_as_t_matches_native() {
    compare(
        &["--filament-type=\"a\\tb\"", "--slice", "0"],
        "filament_type",
        "atb",
        DIRTY,
        &[],
    );
}

#[test]
fn unquoted_backslash_strings_matches_native() {
    compare(
        &["--filament-type=a\\b", "--slice", "0"],
        "filament_type",
        "\"a\\\\b\"",
        DIRTY,
        &[],
    );
}

#[test]
fn trailing_separator_strings_matches_native() {
    compare(
        &["--filament-type=PETG;", "--slice", "0"],
        "filament_type",
        "PETG;",
        DIRTY,
        &[],
    );
}

#[test]
fn empty_interior_element_strings_matches_native() {
    compare(
        &["--filament-type=PETG;;ABS", "--slice", "0"],
        "filament_type",
        "PETG;;ABS",
        DIRTY,
        &[],
    );
}

#[test]
fn comma_is_content_in_strings_matches_native() {
    compare(
        &["--filament-type=PETG,ABS", "--slice", "0"],
        "filament_type",
        "PETG,ABS",
        DIRTY,
        &[],
    );
}

#[test]
fn detached_strings_matches_native() {
    compare(
        &["--filament-type", "PETG", "--slice", "0"],
        "filament_type",
        "PETG",
        DIRTY,
        &[],
    );
}

#[test]
fn repeated_strings_appends_matches_native() {
    compare(
        &[
            "--filament-type=PETG",
            "--slice",
            "0",
            "--filament-type=ABS",
        ],
        "filament_type",
        "PETG;ABS",
        DIRTY,
        &[],
    );
}

#[test]
fn repeated_quoted_strings_appends_matches_native() {
    compare(
        &[
            "--filament-type=\"A;B\"",
            "--filament-type=C",
            "--slice",
            "0",
        ],
        "filament_type",
        "\"A;B\";C",
        DIRTY,
        &[],
    );
}

#[test]
fn spaced_strings_keep_trailing_spaces_matches_native() {
    compare(
        &["--filament-type= PETG ; ABS ", "--slice", "0"],
        "filament_type",
        "\"PETG \";\"ABS \"",
        DIRTY,
        &[],
    );
}

#[test]
fn filament_colour_strings_matches_native() {
    compare(
        &["--filament-colour=#112233", "--slice", "0"],
        "filament_colour",
        "#112233;#FFFFFF",
        ";;;",
        &["; extruder_colour = #112233;#FFFFFF"],
    );
}

#[test]
fn filament_notes_strings_matches_native() {
    compare(
        &["--filament-notes=hello", "--slice", "0"],
        "filament_notes",
        "hello",
        ";filament_notes;filament_notes;",
        &[],
    );
}

#[test]
fn unterminated_quoted_strings_rejected_at_setup() {
    rejects_strings_at_setup(
        &["--filament-type=\"PETG"],
        "unterminated quoted Orca string",
    );
}

#[test]
fn junk_after_quoted_strings_rejected_at_setup() {
    rejects_strings_at_setup(
        &["--filament-type=\"PETG\"x"],
        "expected semicolon after quoted Orca string",
    );
}

fn rejects_strings_at_setup(options: &[&str], reason: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("setup rejection requires Native OrcaSlicer");
        return;
    };
    let root = runner.work_dir();
    let argv = fixture_arguments(root, "0")(options);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let expected_exit = Some(if cfg!(unix) { 254 } else { -2 });
    let native = run(runner.bin(), root, "native", &argv);
    assert_eq!(native.status.code(), expected_exit, "Native at {root:?}");
    assert_eq!(
        String::from_utf8_lossy(&native.stderr).replace("\r\n", "\n"),
        "Invalid value for option --filament-type\n\nsetup params error\n",
        "Native at {root:?}"
    );
    assert!(
        inventory(&root.join("native/cwd/out")).is_empty(),
        "Native at {root:?}"
    );
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert_eq!(ares.status.code(), expected_exit, "Ares at {root:?}");
    assert_eq!(
        String::from_utf8_lossy(&ares.stderr).replace("\r\n", "\n"),
        format!("Params in command line error: \nfilament_type: {reason}\nsetup params error\n"),
        "Ares at {root:?}"
    );
    assert!(ares.stdout.is_empty(), "Ares at {root:?}");
    assert!(
        inventory(&root.join("ares/cwd/out")).is_empty(),
        "Ares at {root:?}"
    );
}

#[test]
fn filament_dev_ams_drying_strings_matches_native() {
    compare(
        &[
            "--filament-dev-ams-drying-ams-limitations=1",
            "--slice",
            "0",
        ],
        "filament_dev_ams_drying_ams_limitations",
        "1",
        ";filament_dev_ams_drying_ams_limitations;filament_dev_ams_drying_ams_limitations;",
        &[],
    );
}

#[test]
fn parallel_printheads_bed_exclude_areas_strings_matches_native() {
    compare(
        &[
            "--parallel-printheads-bed-exclude-areas=0x0,10x0,10x10,0x10",
            "--slice",
            "0",
        ],
        "parallel_printheads_bed_exclude_areas",
        "0x0,10x0,10x10,0x10",
        ";;;parallel_printheads_bed_exclude_areas",
        &[],
    );
}
