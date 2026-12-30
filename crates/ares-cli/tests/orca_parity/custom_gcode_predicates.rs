use crate::runner::native_command::Command;
use std::process::Output;
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::PathBuf,
};

use crate::{
    OrcaRunner, artifacts, golden,
    runner::application::{cli_command, native_arguments},
};

#[path = "custom_gcode_predicates/stock_indx.rs"]
mod stock_indx;

const CUBE: &[u8] = include_bytes!("../../../../tests/parity/mesh-edge-pairing/cube-control.3mf");
const SETTINGS: &str = "Metadata/project_settings.config";

fn project(layer_template: &str) -> Vec<u8> {
    rewrite_archive(CUBE, |name, bytes| {
        if name == SETTINGS {
            let mut settings: serde_json::Value = serde_json::from_slice(bytes).unwrap();
            settings["layer_change_gcode"] = layer_template.into();
            *bytes = serde_json::to_vec(&settings).unwrap();
        }
    })
}

fn rewrite_archive(project: &[u8], edit: impl Fn(&str, &mut Vec<u8>)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(project)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        edit(file.name(), &mut bytes);
        output
            .start_file(file.name(), zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

struct Slice {
    directory: PathBuf,
    process: Output,
    gcode: Option<Vec<u8>>,
}

impl Slice {
    fn successful_gcode(&self) -> &[u8] {
        assert!(
            self.process.status.success(),
            "{:?}: {}",
            self.directory,
            String::from_utf8_lossy(&self.process.stderr)
        );
        self.gcode.as_deref().unwrap()
    }
}

fn slice_pair(
    runner: &OrcaRunner,
    label: &str,
    project: &[u8],
    native_flags: &[String],
) -> [Slice; 2] {
    let directory = tempfile::Builder::new()
        .prefix(&format!("{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = directory.join("input.3mf");
    let native = directory.join("native");
    let actual = directory.join("ares.gcode");
    fs::write(&input, project).unwrap();
    fs::create_dir(&native).unwrap();
    let args = native_arguments(
        native_flags
            .iter()
            .cloned()
            .chain([
                "--slice".into(),
                "1".into(),
                "--outputdir".into(),
                native.to_str().unwrap().into(),
                input.to_str().unwrap().into(),
            ])
            .collect(),
    )
    .unwrap();
    let native_process = Command::new(runner.bin())
        .current_dir(&native)
        .args(args)
        .output()
        .unwrap();
    let actual_process = cli_command()
        .args(["slice", "--plate", "1", "-o"])
        .arg(&actual)
        .arg(&input)
        .output()
        .unwrap();
    [
        ("native", native_process, native.join("plate_1.gcode")),
        ("ares", actual_process, actual),
    ]
    .map(|(side, process, path)| {
        fs::write(directory.join(format!("{side}.stdout")), &process.stdout).unwrap();
        fs::write(directory.join(format!("{side}.stderr")), &process.stderr).unwrap();
        fs::write(
            directory.join(format!("{side}.exit")),
            process.status.to_string(),
        )
        .unwrap();
        let gcode = path.is_file().then(|| fs::read(&path).unwrap());
        Slice {
            directory: directory.clone(),
            process,
            gcode,
        }
    })
}

fn assert_whole(pair: &[Slice; 2]) -> &str {
    let [native, ares] = pair.each_ref().map(Slice::successful_gcode);
    golden::compare_ordered_bytes_generator_only(native, ares)
        .unwrap_or_else(|error| panic!("{}: {error}", pair[0].directory.display()));
    std::str::from_utf8(native).unwrap()
}

#[test]
fn custom_gcode_is_nil_inspects_nullable_slots_without_reading_them() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let layer = "{local idx = 0}\n\
        ; nullable_nil={is_nil(filament_retraction_length[idx])}\n\
        ; nullable_value={is_nil(retraction_length[idx])}\n\
        ; nullable_fallback={is_nil(filament_retraction_length[9])}\n\
        ; nullable_negative={is_nil(filament_retraction_length[-1])}\n\
        ; nullable_scalar={is_nil(layer_height[2])}\n\
        ; nullable_skipped={true ? true : is_nil(missing_optional_setting[2])}\n";
    let pair = slice_pair(&runner, "nullable-elements", &project(layer), &[]);
    let stream = assert_whole(&pair);
    let markers = stream
        .lines()
        .filter(|line| line.starts_with("; nullable_"))
        .take(6)
        .collect::<Vec<_>>();
    assert_eq!(
        markers,
        [
            "; nullable_nil=true",
            "; nullable_value=false",
            "; nullable_fallback=true",
            "; nullable_negative=true",
            "; nullable_scalar=false",
            "; nullable_skipped=true",
        ]
    );
}

fn assert_rejection(label: &str, template: &str, message: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let pair = slice_pair(&runner, label, &project(template), &[]);
    for side in &pair {
        assert_eq!(
            side.process.status.code(),
            Some(156),
            "{:?}",
            side.directory
        );
        assert!(side.gcode.is_none(), "{:?}", side.directory);
        let stderr = String::from_utf8_lossy(&side.process.stderr);
        assert!(stderr.contains(message), "{:?}: {stderr}", side.directory);
    }
    assert_eq!(pair[1].process.stderr, pair[0].process.stderr);
}

#[test]
fn custom_gcode_is_nil_rejects_a_vector_without_an_index() {
    assert_rejection(
        "nullable-bare-vector",
        "; bare={is_nil(filament_retraction_length)}\n",
        "Referencing a vector variable when scalar is expected",
    );
}

#[test]
fn custom_gcode_is_nil_rejects_an_empty_vector() {
    assert_rejection(
        "nullable-empty-vector",
        "{local vals = repeat(0, 1)}\n; empty={is_nil(vals[0])}\n",
        "Indexing an empty vector variable",
    );
}

#[test]
fn custom_gcode_is_nil_rejects_a_non_integer_index() {
    assert_rejection(
        "nullable-float-index",
        "; bad={is_nil(filament_retraction_length[0.5])}\n",
        "Non-integer index is not allowed to address a vector variable.",
    );
}

#[test]
fn custom_gcode_is_nil_rejects_a_non_reference_argument() {
    assert_rejection(
        "nullable-not-reference",
        "; bad={is_nil(1)}\n",
        "Expecting tag variable reference",
    );
}

#[test]
fn custom_gcode_one_of_matches_exact_dynamic_and_literal_patterns() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let layer = r#"{local pattern = "PL."}
; pattern_exact={one_of("PLA", "PETG" "PLA",)}
; pattern_dynamic={one_of("PLA", ~pattern)}
; pattern_literal={one_of("PLA", /P[L]A/)}
; pattern_full_match={one_of("xPLAx", /PL./, ~pattern)}
; pattern_no_list={one_of("PLA")}
; pattern_empty_list={one_of("PLA",)}
; pattern_after_match={one_of("PLA", "PLA", ~"[", /[/)}
; pattern_division={one_of(digits(6 / 2, 1), digits(9 / 3, 1), /3/)}
; pattern_nested={one_of(("PLA" =~ /PL./ ? "PLA" : "PETG"), /P../)}
; pattern_skipped={true ? true : one_of(missing_subject, ~"[")}
"#;
    let pair = slice_pair(&runner, "string-patterns", &project(layer), &[]);
    let stream = assert_whole(&pair);
    let markers = stream
        .lines()
        .filter(|line| line.starts_with("; pattern_"))
        .take(10)
        .collect::<Vec<_>>();
    assert_eq!(
        markers,
        [
            "; pattern_exact=true",
            "; pattern_dynamic=true",
            "; pattern_literal=true",
            "; pattern_full_match=false",
            "; pattern_no_list=false",
            "; pattern_empty_list=false",
            "; pattern_after_match=true",
            "; pattern_division=true",
            "; pattern_nested=true",
            "; pattern_skipped=true",
        ]
    );
}

#[test]
fn custom_gcode_one_of_requires_a_string_subject() {
    assert_rejection(
        "pattern-subject-type",
        "; bad={one_of(1, /1/)}\n",
        "one_of(): First parameter (the string to match against) has to be a string value",
    );
}

#[test]
fn custom_gcode_one_of_requires_a_string_pattern() {
    assert_rejection(
        "pattern-type",
        "; bad={one_of(\"PLA\", 1)}\n",
        "one_of(): Pattern has to be a string value",
    );
}

#[test]
fn custom_gcode_one_of_rejects_an_invalid_dynamic_regex_before_a_match() {
    assert_rejection(
        "pattern-invalid-regex",
        "; bad={one_of(\"PLA\", ~\"[\", \"PLA\")}\n",
        "Regular expression compilation failed",
    );
}

#[test]
fn custom_gcode_one_of_evaluates_pattern_expressions_after_a_match() {
    assert_rejection(
        "pattern-after-match-evaluation",
        "; bad={one_of(\"PLA\", \"PLA\", missing_pattern)}\n",
        "Not a variable name",
    );
}
