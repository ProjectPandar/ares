//! Live Native exports for the single-wall top expansion cases.

use std::{fs, path::PathBuf, process::Command};

use crate::{
    OrcaRunner, artifacts,
    golden::compare_ordered_bytes_generator_only,
    runner::{
        native_api_cli::{NativeCase, sha},
        stages::{self, Stage},
    },
};

pub(super) struct Project {
    pub(super) stock: &'static [u8],
    pub(super) digest: &'static str,
}

pub(super) const X1C: Project = Project {
    stock: include_bytes!("../../../../tests/parity/adaptive-cubic-bodies/x1c-stock.3mf"),
    digest: "8c7a15c59f621035d65d6b513df0248c7ea669f5bb5aa524a7ddda7a4df15fe2",
};
pub(super) const RIB: Project = Project {
    stock: include_bytes!(
        "../../../../tests/parity/arachne-top-wall-inset-depth/stepped-rib-all-walls.3mf"
    ),
    digest: "36acb02c294fe8d7c31cfff15ae20c5ed4ccc7f7d737e4f44a9bca4221cf127f",
};

impl Project {
    fn save(&self, label: &str) -> Option<(OrcaRunner, PathBuf)> {
        let runner = OrcaRunner::from_env().unwrap()?;
        assert_eq!(sha(self.stock), self.digest);
        let root = tempfile::Builder::new()
            .prefix(&format!("top-expansion-{label}-"))
            .tempdir_in(artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        fs::write(root.join("stock.3mf"), self.stock).unwrap();
        stages::run_live(
            runner.bin(),
            ["--export-3mf", "saved.3mf", "stock.3mf"].map(str::to_owned),
            Stage::Export,
            &root,
        )
        .unwrap();
        Some((runner, root))
    }

    pub(super) fn direct(&self, label: &str, distance: &str, options: &[&str]) {
        let Some((runner, root)) = self.save(label) else {
            return;
        };
        let args = ["--top-surface-expansion", distance]
            .into_iter()
            .chain(options.iter().copied())
            .chain(["saved.3mf"]);
        let native = ["--slice", "1", "--outputdir", "native"]
            .into_iter()
            .chain(args.clone());
        stages::run_live(runner.bin(), native.map(str::to_owned), Stage::Slice, &root).unwrap();
        let cli = Command::new(env!("CARGO_BIN_EXE_ares"))
            .current_dir(&root)
            .args(["--slice", "1", "--outputdir", "ares"])
            .args(args)
            .output()
            .unwrap();
        fs::write(root.join("ares.cli.stdout"), &cli.stdout).unwrap();
        fs::write(root.join("ares.cli.stderr"), &cli.stderr).unwrap();
        assert!(cli.status.success(), "Ares {root:?}: {cli:?}");
        let plate = fs::read_to_string(root.join("native/plate_1.gcode")).unwrap();
        assert!(plate.contains(&format!("; top_surface_expansion = {distance}\n")));
        compare_ordered_bytes_generator_only(
            plate.as_bytes(),
            &fs::read(root.join("ares/plate_1.gcode")).unwrap(),
        )
        .unwrap_or_else(|error| panic!("{root:?}: {error}"));
    }

    pub(super) fn resaved(&self, label: &str, distance: &str) {
        let Some((runner, root)) = self.save(label) else {
            return;
        };
        let args = [
            "--export-3mf",
            "override.3mf",
            "--top-surface-expansion",
            distance,
            "saved.3mf",
        ];
        stages::run_live(runner.bin(), args.map(str::to_owned), Stage::Export, &root).unwrap();
        let project = fs::read(root.join("override.3mf")).unwrap();
        let case = NativeCase::slice_live_with_selector(
            &runner,
            &project,
            &format!("top-expansion-slice-{label}-"),
            "1",
        );
        assert!(
            case.native
                .contains(&format!("; top_surface_expansion = {distance}\n"))
        );
        case.compare(ares_core::GenerationMetadata::deterministic(
            2026, 12, 16, 0, 0, 0,
        ));
    }
}
