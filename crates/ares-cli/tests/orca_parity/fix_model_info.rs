//! `Plater::show_object_info` text (`Plater.cpp:23757-23852`) from the source-cut
//! probe (`tools/chain-probe/fix-model.nix`, `show_object_info_span.inc`).

use std::{fs, path::PathBuf, process::Command};

use ares_core::{ObjectInfoSelection, PlaterSession};
use serde_json::Value;

struct Case {
    label: &'static str,
    fixture: &'static str,
    selector: &'static str,
    selection: ObjectInfoSelection,
    expect_raw_markers: bool,
}

const CASES: &[Case] = &[
    Case {
        label: "non-round-volume",
        fixture: "tests/parity/fix-model-info/non-round.3mf",
        selector: "object:0",
        selection: ObjectInfoSelection::Object { object: 0 },
        expect_raw_markers: true,
    },
    Case {
        label: "part-and-modifier",
        fixture: "tests/parity/planar-cut/split-nonmodel-modifier.3mf",
        selector: "object:0",
        selection: ObjectInfoSelection::Object { object: 0 },
        expect_raw_markers: true,
    },
    Case {
        label: "scaled-rotated-instance",
        fixture: "tests/parity/fix-model-info/scaled-rotated.3mf",
        selector: "instance:0:0",
        selection: ObjectInfoSelection::Instance {
            object: 0,
            instance: 0,
        },
        expect_raw_markers: true,
    },
    Case {
        label: "second-instance",
        fixture: "tests/parity/planar-cut/clone-two-instance.3mf",
        selector: "instance:0:1",
        selection: ObjectInfoSelection::Instance {
            object: 0,
            instance: 1,
        },
        expect_raw_markers: true,
    },
    Case {
        label: "selected-part",
        fixture: "tests/parity/planar-cut/split-nonmodel-modifier.3mf",
        selector: "part:0:0:1",
        selection: ObjectInfoSelection::Part {
            object: 0,
            instance: 0,
            volume: 1,
        },
        expect_raw_markers: true,
    },
    Case {
        label: "whole-multi-instance-object",
        fixture: "tests/parity/planar-cut/clone-two-instance.3mf",
        selector: "object:0",
        selection: ObjectInfoSelection::Object { object: 0 },
        expect_raw_markers: false,
    },
    Case {
        label: "multi-parts",
        fixture: "tests/parity/fix-model-info/non-round.3mf",
        selector: "multi-parts:2",
        selection: ObjectInfoSelection::MultipleParts(2),
        expect_raw_markers: false,
    },
    Case {
        label: "multi-objects",
        fixture: "tests/parity/fix-model-info/non-round.3mf",
        selector: "multi-objects:2",
        selection: ObjectInfoSelection::MultipleObjects(2),
        expect_raw_markers: false,
    },
    Case {
        label: "closed",
        fixture: "tests/parity/fix-model-info/non-round.3mf",
        selector: "closed",
        selection: ObjectInfoSelection::Closed,
        expect_raw_markers: false,
    },
    Case {
        label: "open-mesh",
        fixture: "tests/parity/fix-model/damaged-open.3mf",
        selector: "object:0",
        selection: ObjectInfoSelection::Object { object: 0 },
        expect_raw_markers: true,
    },
];

#[test]
fn show_object_info_text_matches_native_probe() {
    let Some(probe) = std::env::var_os("ARES_ORCA_FIX_MODEL_BIN").map(PathBuf::from) else {
        eprintln!("SKIPPED: ARES_ORCA_FIX_MODEL_BIN is unset; object info probe not executed");
        return;
    };
    let repo = crate::runner::repo_root();
    for case in CASES {
        let root = tempfile::Builder::new()
            .prefix("fix-model-info-probe-")
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let tmp = root.join("tmp");
        fs::create_dir_all(&tmp).unwrap();
        let manifest = root.join("manifest.json");
        let output = Command::new(&probe)
            .args(["info", case.selector])
            .arg(repo.join(case.fixture))
            .arg(root.join("unused.3mf"))
            .arg(&manifest)
            .env("TMPDIR", &tmp)
            .env("LC_ALL", "C")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}: {}",
            case.label,
            String::from_utf8_lossy(&output.stderr)
        );
        let native: Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
        assert_eq!(native["ok"], true, "{}", case.label);
        let session = PlaterSession::load(fs::read(repo.join(case.fixture)).unwrap()).unwrap();
        let report = session.selection_info(case.selection).unwrap();
        assert_eq!(
            report.text, native["text"],
            "{}: show_object_info text",
            case.label
        );
        assert_eq!(
            report.warning, native["warning"],
            "{}: warning flag",
            case.label
        );
        if case.expect_raw_markers {
            let raw = native["raw_text"].as_str().unwrap();
            assert!(
                raw.contains("<Error>") && raw.contains("</Error>"),
                "{}",
                case.label
            );
            assert!(!report.text.contains("<Error>"), "{}", case.label);
        }
    }
}
