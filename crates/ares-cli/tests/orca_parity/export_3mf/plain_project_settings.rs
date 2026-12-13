use std::fs;
use std::path::Path;
use std::process::Command;

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

macro_rules! plain_project_settings_case {
    ($name:ident, $file:literal) => {
        #[test]
        fn $name() {
            compare_plain_project_settings($file);
        }
    };
}

plain_project_settings_case!(
    unsliced_plain_bambu_boundary_empty_project_settings_matches_native,
    "bambu-boundary-empty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_bambu_boundary_nonempty_project_settings_matches_native,
    "bambu-boundary-nonempty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_bambu_modern_empty_project_settings_matches_native,
    "bambu-modern-empty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_bambu_modern_nonempty_project_settings_matches_native,
    "bambu-modern-nonempty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_bambu_modern_unknown_project_settings_matches_native,
    "bambu-modern-unknown-project-config.3mf"
);
plain_project_settings_case!(
    unsliced_plain_old_untagged_orca_empty_project_settings_matches_native,
    "old-untagged-orca-empty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_old_untagged_orca_nonempty_project_settings_matches_native,
    "old-untagged-orca-nonempty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_other_empty_project_settings_matches_native,
    "other-empty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_other_nonempty_project_settings_matches_native,
    "other-nonempty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_other_unknown_project_settings_matches_native,
    "other-unknown-project-config.3mf"
);
plain_project_settings_case!(
    unsliced_plain_prusa_empty_project_settings_matches_native,
    "prusa-empty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_prusa_nonempty_project_settings_matches_native,
    "prusa-nonempty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_tagged_orca_empty_project_settings_matches_native,
    "tagged-orca-empty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_tagged_orca_nonempty_project_settings_matches_native,
    "tagged-orca-nonempty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_tagged_orca_precedence_empty_project_settings_matches_native,
    "tagged-orca-precedence-empty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_tagged_orca_precedence_nonempty_project_settings_matches_native,
    "tagged-orca-precedence-nonempty.3mf"
);
plain_project_settings_case!(
    unsliced_plain_tagged_orca_unknown_project_settings_matches_native,
    "tagged-orca-unknown-project-config.3mf"
);

fn compare_plain_project_settings(file: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let dir = runner.work_dir();
    fs::copy(
        repo_root()
            .join("tests/parity/three-mf-geometry-import")
            .join(file),
        dir.join(file),
    )
    .unwrap();
    let path = dir.join("export.3mf");
    let invoke = |bin: &Path| {
        Command::new(bin)
            .current_dir(dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--export-3mf", "export.3mf"])
            .arg(file)
            .output()
            .unwrap()
    };
    let native = invoke(runner.bin());
    assert!(
        native.status.success(),
        "Native export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&native.stderr)
    );
    let expected = archive_members(&path);
    fs::remove_file(&path).unwrap();
    let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")));
    assert!(
        ares.status.success(),
        "export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_archive_members(&expected, &archive_members(&path), &path);
}
