use std::fs;
use std::path::Path;
use std::process::Command;

use super::{OrcaRunner, archive_members, compare_archive_members};
use crate::runner::repo_root;

macro_rules! plain_orient_cases {
    ($($name:ident: $dir:literal, $file:literal);* $(;)?) => {
        $(
            #[test]
            fn $name() {
                compare_plain_orient_matches_native($dir, $file);
            }
        )*
    };
}

plain_orient_cases! {
    plain_orient_raw_altstem: "export-stl-plain-raw", "altstem.3mf";
    plain_orient_raw_noname: "export-stl-plain-raw", "noname.3mf";
    plain_orient_raw_plain: "export-stl-plain-raw", "plain.3mf";
    plain_orient_raw_multi: "export-stl-plain-raw", "multi.3mf";
    plain_orient_bambu_boundary_absent:
        "three-mf-geometry-import", "bambu-boundary-absent.3mf";
    plain_orient_bambu_boundary_empty:
        "three-mf-geometry-import", "bambu-boundary-empty.3mf";
    plain_orient_bambu_boundary_nonempty:
        "three-mf-geometry-import", "bambu-boundary-nonempty.3mf";
    plain_orient_bambu_future_format:
        "three-mf-geometry-import", "bambu-future-format.3mf";
    plain_orient_bambu_malformed_project_config:
        "three-mf-geometry-import", "bambu-malformed-project-config.3mf";
    plain_orient_bambu_modern_absent:
        "three-mf-geometry-import", "bambu-modern-absent.3mf";
    plain_orient_bambu_modern_empty:
        "three-mf-geometry-import", "bambu-modern-empty.3mf";
    plain_orient_bambu_modern_nonempty:
        "three-mf-geometry-import", "bambu-modern-nonempty.3mf";
    plain_orient_bambu_modern_unknown_project_config:
        "three-mf-geometry-import", "bambu-modern-unknown-project-config.3mf";
    plain_orient_bambu_versioned_components:
        "three-mf-geometry-import", "bambu-versioned-components.3mf";
    plain_orient_malformed_project_config:
        "three-mf-geometry-import", "malformed-project-config.3mf";
    plain_orient_old_untagged_orca_absent:
        "three-mf-geometry-import", "old-untagged-orca-absent.3mf";
    plain_orient_old_untagged_orca_empty:
        "three-mf-geometry-import", "old-untagged-orca-empty.3mf";
    plain_orient_old_untagged_orca_nonempty:
        "three-mf-geometry-import", "old-untagged-orca-nonempty.3mf";
    plain_orient_other_absent:
        "three-mf-geometry-import", "other-absent.3mf";
    plain_orient_other_components_instances:
        "three-mf-geometry-import", "other-components-instances.3mf";
    plain_orient_other_empty:
        "three-mf-geometry-import", "other-empty.3mf";
    plain_orient_other_nonempty:
        "three-mf-geometry-import", "other-nonempty.3mf";
    plain_orient_other_unknown_project_config:
        "three-mf-geometry-import", "other-unknown-project-config.3mf";
    plain_orient_prusa_absent:
        "three-mf-geometry-import", "prusa-absent.3mf";
    plain_orient_prusa_components_instances:
        "three-mf-geometry-import", "prusa-components-instances.3mf";
    plain_orient_prusa_empty:
        "three-mf-geometry-import", "prusa-empty.3mf";
    plain_orient_prusa_future_format:
        "three-mf-geometry-import", "prusa-future-format.3mf";
    plain_orient_prusa_legacy_print_config:
        "three-mf-geometry-import", "prusa-legacy-print-config.3mf";
    plain_orient_prusa_model_config:
        "three-mf-geometry-import", "prusa-model-config.3mf";
    plain_orient_prusa_nonempty:
        "three-mf-geometry-import", "prusa-nonempty.3mf";
    plain_orient_prusa_versioned_components:
        "three-mf-geometry-import", "prusa-versioned-components.3mf";
    plain_orient_tagged_orca_absent:
        "three-mf-geometry-import", "tagged-orca-absent.3mf";
    plain_orient_tagged_orca_empty:
        "three-mf-geometry-import", "tagged-orca-empty.3mf";
    plain_orient_tagged_orca_nonempty:
        "three-mf-geometry-import", "tagged-orca-nonempty.3mf";
    plain_orient_tagged_orca_precedence_absent:
        "three-mf-geometry-import", "tagged-orca-precedence-absent.3mf";
    plain_orient_tagged_orca_precedence_empty:
        "three-mf-geometry-import", "tagged-orca-precedence-empty.3mf";
    plain_orient_tagged_orca_precedence_nonempty:
        "three-mf-geometry-import", "tagged-orca-precedence-nonempty.3mf";
    plain_orient_tagged_orca_unknown_project_config:
        "three-mf-geometry-import", "tagged-orca-unknown-project-config.3mf";
}

fn compare_plain_orient_matches_native(dir_name: &str, file: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = runner.work_dir();
    fs::copy(
        repo_root().join("tests/parity").join(dir_name).join(file),
        dir.join(file),
    )
    .unwrap();
    let path = dir.join("export.3mf");
    let invoke = |bin: &Path| {
        crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(dir)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(["--orient", "1", "--export-3mf", "export.3mf", file]),
        )
    };
    let native = invoke(runner.bin());
    assert!(
        native.status.success(),
        "Native export failed for {file} in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&native.stderr)
    );
    let expected = archive_members(&path);
    fs::remove_file(&path).unwrap();
    let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")));
    assert!(
        ares.status.success(),
        "Ares export failed for {file} in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_archive_members(&expected, &archive_members(&path), &path);
}
