use std::fs;
use std::path::Path;
use std::process::Command;

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

#[cfg(target_os = "linux")]
#[path = "plain_filament_slots.rs"]
mod plain_filament_slots;
#[cfg(target_os = "linux")]
#[path = "plain_inherited_presets.rs"]
mod plain_inherited_presets;

macro_rules! plain_defaults_case {
    ($name:ident, $dir:literal, $file:literal) => {
        #[test]
        fn $name() {
            compare_plain_defaults($dir, $file);
        }
    };
}

plain_defaults_case!(
    unsliced_plain_defaults_plain_matches_native,
    "export-stl-plain-raw",
    "plain.3mf"
);
plain_defaults_case!(
    unsliced_plain_defaults_altstem_matches_native,
    "export-stl-plain-raw",
    "altstem.3mf"
);
plain_defaults_case!(
    unsliced_plain_defaults_noname_matches_native,
    "export-stl-plain-raw",
    "noname.3mf"
);
plain_defaults_case!(
    unsliced_plain_defaults_other_absent_matches_native,
    "three-mf-geometry-import",
    "other-absent.3mf"
);
plain_defaults_case!(
    unsliced_plain_defaults_plain_extruder2_matches_native,
    "two-loaded-filament-arrange",
    "plain-extruder2.3mf"
);

fn compare_plain_defaults(dir_name: &str, file: &str) {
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
