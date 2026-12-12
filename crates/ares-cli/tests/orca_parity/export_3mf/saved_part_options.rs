use std::path::Path;

use super::saved_multi_object::{check, native_generated_input};
use crate::OrcaRunner;

fn generated_check(runner: &OrcaRunner, root: &Path, label: &str, seed: &str) {
    let input = native_generated_input(runner, &root.join(format!("source-{label}")), seed);
    check(runner, &root.join(label), &input);
}

/// A part carrying its own print setting (`wall_loops=3` in the part
/// record, the state the object-settings dialog writes for a selected
/// volume: `GUI_ObjectSettings.cpp:324-336` copies differing print
/// keys into the volume config; the writer emits each volume's own
/// config keys, `bbs_3mf.cpp:8395-8400`).
#[test]
fn unsliced_saved_part_option_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("part-option"),
        "part-option",
        "tests/parity/saved-part-options/part.3mf",
    );
}

/// Both clones of a shared-mesh pair carry the same part option: the
/// writer emits each volume's config independently of mesh sharing
/// (`bbs_3mf.cpp:7371-7392` sharing, `:8395-8400` config).
#[test]
fn unsliced_saved_part_option_shared_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("part-option-shared"),
        "part-option-shared",
        "tests/parity/saved-part-options/part-shared.3mf",
    );
}

/// A two-part object whose parts each carry a part option (a GUI
/// multipart merge shape: `GUI_ObjectList.cpp:3132`).
#[test]
fn unsliced_saved_part_option_multipart_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("part-option-multipart"),
        "part-option-multipart",
        "tests/parity/saved-part-options/multipart.3mf",
    );
}

/// An object carrying its own print setting (`wall_loops=3` in the
/// object record): the writer emits each object's own config keys
/// after its name (`bbs_3mf.cpp:8324-8326`).
#[test]
fn unsliced_saved_object_option_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("object-option"),
        "object-option",
        "tests/parity/saved-part-options/object.3mf",
    );
}

/// A part carrying two print settings stored in reverse alphabetical
/// order: config keys are written from the ordered config map
/// (`Config.hpp:3119`, `Config.cpp:1923-1931`).
#[test]
fn unsliced_saved_part_option_keys_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("part-option-keys"),
        "part-option-keys",
        "tests/parity/saved-part-options/part-keys.3mf",
    );
}

/// A rotated instance whose part carries a print setting: rotating
/// is an Object Manipulation state (`Selection.cpp:1343`) and the
/// part config is written unchanged (`bbs_3mf.cpp:8395-8400`).
#[test]
fn unsliced_saved_rotated_instance_part_option_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    generated_check(
        &runner,
        &runner.work_dir().join("rotated-part-option"),
        "rotated-part-option",
        "tests/parity/saved-part-options/rotated.3mf",
    );
}

const CANONICAL_SEED: &[u8] =
    include_bytes!("../../../../../tests/parity/saved-part-options/canonical.3mf");

/// Part options stored with non-canonical spellings (`wall_loops`
/// `03`, `bridge_flow` `1.00`, `sparse_infill_density` `20.0%`,
/// `print_extruder_id` `01,002`): the written value is the typed
/// value re-serialized (`opt_serialize`, `bbs_3mf.cpp:8399`), so
/// both executables canonicalize the same stored text.
#[test]
fn unsliced_saved_part_option_canonical_spellings_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    check(
        &runner,
        &runner.work_dir().join("part-option-canonical"),
        CANONICAL_SEED,
    );
}

const NIL_SEED: &[u8] = include_bytes!("../../../../../tests/parity/saved-part-options/nil.3mf");

/// Part options holding nullable speed lists with `nil` elements:
/// the writer emits the typed lists with their `nil` markers
/// (`Config.hpp:909-918`, `:1488-1498`).
#[test]
fn unsliced_saved_part_option_nil_lists_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    check(
        &runner,
        &runner.work_dir().join("part-option-nil"),
        NIL_SEED,
    );
}
