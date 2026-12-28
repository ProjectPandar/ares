use std::{fs, path::Path};

use super::{comparator::Member, invoke, read_members};
use crate::{OrcaRunner, native_wall_clock::result_comparison_bytes, runner::repo_root};

#[path = "dynamic_nozzle_map_metadata.rs"]
mod dynamic_nozzle_map_metadata;
#[path = "flush_volume_luminance_threshold.rs"]
mod flush_volume_luminance_threshold;
#[path = "slice_info_filament_switcher.rs"]
mod slice_info_filament_switcher;
#[path = "slice_info_nozzle_hrc.rs"]
mod slice_info_nozzle_hrc;
#[path = "stl_plate_json_metadata.rs"]
mod stl_plate_json_metadata;

pub(super) fn compare(
    fixture: &str,
    selector: &str,
    options: &[&str],
    member: &str,
    check: impl FnOnce(&[u8], &[u8]),
) {
    let mut args = vec!["--slice", selector];
    args.extend_from_slice(options);
    compare_member(fixture, &args, member, check);
}

pub(super) fn compare_member(
    fixture: &str,
    options: &[&str],
    member: &str,
    check: impl FnOnce(&[u8], &[u8]),
) {
    fn extract<'a>(entries: &'a [Member], member: &str) -> &'a [u8] {
        let mut matches = entries.iter().filter(|entry| entry.name == member);
        let bytes = &matches.next().unwrap().bytes;
        assert!(matches.next().is_none(), "duplicate {member}");
        bytes
    }
    compare_exports(fixture, options, |native, ares| {
        check(extract(native, member), extract(ares, member));
    });
}

pub(super) fn compare_exports(
    fixture: &str,
    options: &[&str],
    check: impl FnOnce(&[Member], &[Member]),
) {
    compare_archives(fixture, options, |native, ares| check(&native, &ares));
}

pub(super) fn compare_archives(
    fixture: &str,
    options: &[&str],
    check: impl FnOnce(Vec<Member>, Vec<Member>),
) {
    compare_with_save_options(fixture, &[], options, check);
}

pub(super) fn compare_with_save_options(
    fixture: &str,
    save_options: &[&str],
    options: &[&str],
    check: impl FnOnce(Vec<Member>, Vec<Member>),
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let save = root.join("save/cwd");
    fs::create_dir_all(&save).unwrap();
    let input = repo_root().join("tests/parity").join(fixture);
    let mut save_args = save_options.to_vec();
    save_args.extend(["--export-3mf", "saved.3mf", input.to_str().unwrap()]);
    assert_eq!(
        invoke(runner.bin(), &save, &save_args),
        Some(0),
        "Native resave of {fixture} in {root:?}"
    );
    let saved = save.join("saved.3mf");
    let mut args = options.to_vec();
    args.extend(["--export-3mf", "out.3mf", saved.to_str().unwrap()]);
    let export = |bin: &Path, engine: &str| {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        assert_eq!(
            invoke(bin, &cwd, &args),
            Some(0),
            "{engine} export in {cwd:?}"
        );
        let result = result_comparison_bytes(&fs::read(cwd.join("result.json")).unwrap());
        (result, read_members(&cwd.join("out.3mf")))
    };
    let native = export(runner.bin(), "native");
    let ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(native.0, ares.0, "slice report for {fixture}");
    check(native.1, ares.1);
}
