use std::{path::Path, process::Command};

use crate::{
    OrcaRunner,
    case_support::export_3mf::archive_members,
    runner::{repo_root, stages},
};

pub(super) fn saved_project(fixture: &str) -> Option<OrcaRunner> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let input = repo_root().join("tests/parity").join(fixture);
    if fixture.ends_with(".stl") {
        resave_stl(&runner, &input);
    } else {
        super::repair::resave(&runner, &input);
    }
    Some(runner)
}

pub(super) fn compare_3mf(runner: &OrcaRunner, label: &str) {
    let export = |side: &str, binary: &Path| {
        let dir = runner.work_dir().join(format!("{label}-{side}"));
        let mut command = Command::new(binary);
        command.current_dir(&dir).args([
            "--repair",
            "--export-3mf",
            "model.3mf",
            "--outputdir",
            "report",
            "../saved.3mf",
        ]);
        let (status, stderr) = super::run_process(&mut command, &dir, side == "native");
        assert_eq!(
            status,
            Some(0),
            "{side}: {}",
            String::from_utf8_lossy(&stderr)
        );
        assert_eq!(stderr, b"", "{side}");
        archive_members(&dir.join("report/model.3mf"))
    };
    let expected = export("native", runner.bin());
    let actual = export("ares", Path::new(env!("CARGO_BIN_EXE_ares")));
    assert_eq!(actual.len(), expected.len());
    for ((name, bytes), (reference_name, reference)) in actual.iter().zip(&expected) {
        assert_eq!(name, reference_name);
        assert_eq!(bytes.len(), reference.len(), "{name}");
        assert_eq!(
            bytes.iter().zip(reference).position(|(a, b)| a != b),
            None,
            "first differing byte in {name}"
        );
    }
}

pub(super) fn resave_stl(runner: &OrcaRunner, input: &Path) {
    let profiles = repo_root().join("OrcaSlicer/resources/profiles/Snapmaker");
    let machine = profiles.join("machine/Snapmaker U1 (0.4 nozzle).json");
    let process = profiles.join("process/0.20 Standard @Snapmaker U1 (0.4 nozzle).json");
    let filament = profiles.join("filament/Generic PETG @U1 0.4 nozzle.json");
    stages::run_live(
        runner.bin(),
        [
            "--load-settings".to_owned(),
            format!("{};{}", machine.display(), process.display()),
            "--load-filaments".to_owned(),
            filament.to_str().unwrap().to_owned(),
            "--arrange".to_owned(),
            "1".to_owned(),
            "--export-3mf".to_owned(),
            "saved.3mf".to_owned(),
            input.to_str().unwrap().to_owned(),
        ],
        stages::Stage::Export,
        runner.work_dir(),
    )
    .unwrap();
}

macro_rules! closed_shells {
    ($case:ident, $fixture:literal, $filename:literal) => {
        mod $case {
            #[test]
            fn repair_preserves_indexed_3mf() {
                if let Some(runner) = super::saved_project($fixture) {
                    super::compare_3mf(&runner, stringify!($case));
                }
            }

            fn compare_stl(plural: bool) {
                if let Some(runner) = super::saved_project($fixture) {
                    super::super::compare_prepared_project(
                        &runner,
                        stringify!($case),
                        plural,
                        true,
                        &[$filename],
                    );
                }
            }

            #[test]
            fn repair_preserves_export_stl_bytes() {
                compare_stl(false);
            }

            #[test]
            fn repair_preserves_export_stls_bytes() {
                compare_stl(true);
            }
        }
    };
}

closed_shells!(
    arachne_split,
    "mesh-edge-pairing/arachne-split.3mf",
    "obj_1_cube10.stl"
);
closed_shells!(
    split_original,
    "mesh-edge-pairing/split-original.3mf",
    "obj_1_cube10.stl"
);
closed_shells!(
    bridge_support,
    "saved-sliced-plate-bbox/bridge-support-enabled.3mf",
    "obj_1_bridge.stl"
);
closed_shells!(
    bridge,
    "support-blocker-sliced/bridge.stl",
    "obj_1_bridge.stl"
);
closed_shells!(
    porch,
    "support-blocker-sliced/x1c-porch-support-enabled.3mf",
    "obj_1_porch.stl"
);
