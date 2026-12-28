use std::fs;
use std::path::Path;
use std::process::Command;

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

macro_rules! plain_metadata_case {
    ($name:ident, $file:literal) => {
        #[test]
        fn $name() {
            compare_plain_metadata($file);
        }
    };
}

plain_metadata_case!(
    unsliced_plain_bambu_boundary_absent_metadata_matches_native,
    "bambu-boundary-absent.3mf"
);
plain_metadata_case!(
    unsliced_plain_bambu_modern_absent_metadata_matches_native,
    "bambu-modern-absent.3mf"
);
plain_metadata_case!(
    unsliced_plain_old_untagged_orca_absent_metadata_matches_native,
    "old-untagged-orca-absent.3mf"
);
plain_metadata_case!(
    unsliced_plain_prusa_absent_metadata_matches_native,
    "prusa-absent.3mf"
);
plain_metadata_case!(
    unsliced_plain_tagged_orca_absent_metadata_matches_native,
    "tagged-orca-absent.3mf"
);
plain_metadata_case!(
    unsliced_plain_tagged_orca_precedence_absent_metadata_matches_native,
    "tagged-orca-precedence-absent.3mf"
);

fn compare_plain_metadata(file: &str) {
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
        crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(dir)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(["--export-3mf", "export.3mf"])
                .arg(file),
        )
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
