use std::io::{Cursor, Read as _, Write as _};
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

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

/// Insert one bool metadata entry into the model settings of a
/// Native-written input. Native only ever writes `0`/`1` for bool
/// entries (`ConfigOptionBool::serialize`;
/// `ConfigOptionBoolsTempl::serialize_single_value`), so these
/// spellings cannot come from a Native writer; each witness is a
/// Native-resaved tracked project with this one targeted edit.
fn with_bool_entry(input: &[u8], object_level: bool, key: &str, value: &str) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    let mut rewritten = false;
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/model_settings.config" {
            let text = String::from_utf8(bytes).unwrap();
            let entry = format!("<metadata key=\"{key}\" value=\"{value}\"/>\n    ");
            let anchor = if object_level {
                "<metadata key=\"name\""
            } else {
                "<mesh_stat"
            };
            assert!(text.contains(anchor), "model settings anchor present");
            let text = text.replacen(anchor, &format!("{entry}{anchor}"), 1);
            rewritten = true;
            bytes = text.into_bytes();
        }
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(&bytes).unwrap();
    }
    assert!(rewritten, "model settings member rewritten");
    archive.finish().unwrap().into_inner()
}

fn bool_spelling_check(runner: &OrcaRunner, root: &Path, spelling: (&str, &str, bool, &str, &str)) {
    let (label, seed, object_level, key, value) = spelling;
    let generated = native_generated_input(runner, &root.join(format!("source-{label}")), seed);
    let input = with_bool_entry(&generated, object_level, key, value);
    check(runner, root, &input);
}

/// A part scalar bool stored as `on`: loading substitutes through
/// `enum_looks_like_true_value` (`Config.cpp:690-694`,
/// `Config.hpp:118-121`), so both executables write `1`.
#[test]
fn unsliced_saved_part_bool_on_spelling_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    bool_spelling_check(
        &runner,
        &runner.work_dir().join("part-bool-on"),
        (
            "part-bool-on",
            "tests/parity/saved-part-options/part.3mf",
            false,
            "detect_thin_wall",
            "on",
        ),
    );
}

/// A part scalar bool stored as `enabled,0`: the scalar rule reads
/// the whole string, not the first element (`Config.cpp:694`),
/// so both executables write `0`.
#[test]
fn unsliced_saved_part_bool_enabled_zero_spelling_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    bool_spelling_check(
        &runner,
        &runner.work_dir().join("part-bool-enabled-zero"),
        (
            "part-bool-enabled-zero",
            "tests/parity/saved-part-options/part.3mf",
            false,
            "detect_thin_wall",
            "enabled,0",
        ),
    );
}

/// An object scalar bool stored as `on` (`Config.cpp:690-694`):
/// the object-config load path takes the same substitution.
#[test]
fn unsliced_saved_object_bool_on_spelling_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    bool_spelling_check(
        &runner,
        &runner.work_dir().join("object-bool-on"),
        (
            "object-bool-on",
            "tests/parity/saved-part-options/object.3mf",
            true,
            "enable_support",
            "on",
        ),
    );
}

/// A bool vector whose option default is a single `1`, stored as
/// `on,off`: each enum-like element substitutes with the
/// defaults-to-true verdict (`Config.cpp:672-681`,
/// `Config.hpp:2035`), so both executables write `1,1`.
#[test]
fn unsliced_saved_part_bools_default_true_spelling_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    bool_spelling_check(
        &runner,
        &runner.work_dir().join("part-bools-default-true"),
        (
            "part-bools-default-true",
            "tests/parity/saved-part-options/part.3mf",
            false,
            "enable_overhang_speed",
            "on,off",
        ),
    );
}

/// A bool vector whose option default is `0`, stored as `yes`:
/// the element substitutes to false (`Config.cpp:672-681`), so
/// both executables write `0`.
#[test]
fn unsliced_saved_part_bools_default_false_spelling_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    bool_spelling_check(
        &runner,
        &runner.work_dir().join("part-bools-default-false"),
        (
            "part-bools-default-false",
            "tests/parity/saved-part-options/part.3mf",
            false,
            "slowdown_for_curled_perimeters",
            "yes",
        ),
    );
}

/// A part scalar bool stored as `1` (the unedited control): the
/// wire passes through unchanged on both executables.
#[test]
fn unsliced_saved_part_bool_one_spelling_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    bool_spelling_check(
        &runner,
        &runner.work_dir().join("part-bool-one"),
        (
            "part-bool-one",
            "tests/parity/saved-part-options/part.3mf",
            false,
            "detect_thin_wall",
            "1",
        ),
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
