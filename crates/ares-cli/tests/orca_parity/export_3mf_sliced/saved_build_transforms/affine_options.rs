use std::{fs, path::Path};

use sha2::{Digest, Sha256};

use super::super::super::export_3mf_sliced_rejection::rewrite_project;
use super::super::{comparator, invoke};
use super::{PROJECT, sliced_archive_matches, write_rotated_input};
use crate::OrcaRunner;

const OPTION_KEY: &str = "wall_loops";
const OPTION_VALUE: &str = "3";
// Frozen contents of the Native-resaved inputs: sha256 over each
// archive member's name and bytes in archive order. Member bytes
// are identical across runs and lanes; zip timestamps are not, so
// the freeze is over contents, not the archive file bytes.
const PART_OPTION_INPUT_SHA256: &str =
    "0bafda0d77b194592969253cd041839106e7a750b28d55fea439c659d767332f";
const OBJECT_OPTION_INPUT_SHA256: &str =
    "0f2b845a28d7bf1f7dfe7b4d9ae875588852126b991dfc5f7cfbe02d2d9374ca";

/// A rotated single instance whose part carries a print setting
/// (`wall_loops=3` in the part record): the sliced export writes
/// each volume's own config keys (`bbs_3mf.cpp:8395-8400`), as the
/// unsliced route already does.
#[test]
fn saved_sliced_archive_preserves_rotated_single_instance_part_option() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input = write_option_input(
        &runner,
        root,
        "rotated-single-part-option",
        false,
        PART_OPTION_INPUT_SHA256,
    );
    sliced_archive_matches(&runner, root, "rotated-single-part-option", &input, "0");
}

/// A rotated single instance whose object carries a print setting
/// (`wall_loops=3` in the object record): the sliced export writes
/// each object's own config keys (`bbs_3mf.cpp:8324-8326`).
#[test]
fn saved_sliced_archive_preserves_rotated_single_instance_object_option() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input = write_option_input(
        &runner,
        root,
        "rotated-single-object-option",
        true,
        OBJECT_OPTION_INPUT_SHA256,
    );
    sliced_archive_matches(&runner, root, "rotated-single-object-option", &input, "0");
}

// Generator: take the Native-resaved rotated input, insert the option
// metadata at archive level (the image of the object-settings
// dialog state), re-export unsliced through Native so the measured
// sliced input is Native-written and frozen by sha256.
fn write_option_input(
    runner: &OrcaRunner,
    root: &Path,
    label: &str,
    at_object: bool,
    hashes: &str,
) -> Vec<u8> {
    let base = write_rotated_input(runner, root, label, false);
    let entry = format!("<metadata key=\"{OPTION_KEY}\" value=\"{OPTION_VALUE}\"/>");
    let seed = rewrite_project(&base, |name, xml| {
        if name != "Metadata/model_settings.config" {
            return xml.to_owned();
        }
        if at_object {
            let Some((head, tail)) = xml.split_once("<object id=\"") else {
                panic!("object record missing");
            };
            let Some((attrs, rest)) = tail.split_once('>') else {
                panic!("object tag unterminated");
            };
            format!("{head}<object id=\"{attrs}>\n    {entry}{rest}")
        } else {
            xml.replacen("<mesh_stat", &format!("{entry}\n       <mesh_stat"), 1)
        }
    });
    let resave = root.join(format!("{label}-option-resave/cwd"));
    fs::create_dir_all(resave.join("out")).unwrap();
    fs::write(resave.join("seed.3mf"), &seed).unwrap();
    assert_eq!(
        invoke(
            runner.bin(),
            &resave,
            &["--arrange", "0", "--export-3mf", PROJECT, "seed.3mf"],
        ),
        Some(0)
    );
    let input = fs::read(resave.join(PROJECT)).unwrap();
    let members = comparator::read_members(&resave.join(PROJECT));
    let settings = members
        .iter()
        .find(|member| member.name == "Metadata/model_settings.config")
        .unwrap();
    assert!(
        String::from_utf8_lossy(&settings.bytes).contains(OPTION_KEY),
        "option lost in Native resave"
    );
    assert_eq!(contents_sha256(&members), hashes, "resaved input drifted");
    input
}

fn contents_sha256(members: &[comparator::Member]) -> String {
    let mut hasher = Sha256::new();
    for member in members {
        hasher.update(member.name.as_bytes());
        hasher.update([0]);
        hasher.update(&member.bytes);
        hasher.update([0]);
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
