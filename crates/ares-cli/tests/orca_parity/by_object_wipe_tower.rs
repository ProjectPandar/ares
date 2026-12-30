use ares_core::GenerationMetadata;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

fn slice_and_compare(project: &[u8], label: &str) -> String {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return String::new();
    };
    let case = NativeCase::slice(&runner, project, label);
    case.compare(GenerationMetadata::default());
    case.native
}

#[test]
fn by_object_copies_of_one_colourful_object_print_together_with_tower() {
    for label in ["xplorer-two", "mytoolchanger-two"] {
        let project: &[u8] = match label {
            "xplorer-two" => {
                &include_bytes!("../../../../tests/parity/by-object-wipe-tower/xplorer-two.3mf")[..]
            }
            "mytoolchanger-two" => &include_bytes!(
                "../../../../tests/parity/by-object-wipe-tower/mytoolchanger-two.3mf"
            )[..],
            _ => unreachable!(),
        };
        let native = slice_and_compare(project, &format!("by-object-tower-copies-{label}-"));
        if native.is_empty() {
            return;
        }
        // 2.5.5 PrintApply.cpp:1384,2264 / Print.cpp:808 count two copies in
        // normalize_fdm_2, which switches the prime tower off.
        assert!(
            !native.contains("TYPE:Prime tower")
                && !native.contains("; CP TOOLCHANGE START\n")
                && !native.contains("; WIPE_TOWER_START\n"),
            "{label}: expected no wipe tower in {native:.60}"
        );
    }
}

#[test]
fn by_object_timelapse_ignores_the_unused_tower_and_lists_no_printed_objects() {
    for (label, project) in [
        (
            "xplorer-near",
            &include_bytes!("../../../../tests/parity/by-object-wipe-tower/xplorer-near.3mf")[..],
        ),
        (
            "mytoolchanger-near",
            &include_bytes!("../../../../tests/parity/by-object-wipe-tower/mytoolchanger-near.3mf")
                [..],
        ),
    ] {
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            return;
        };
        let case =
            NativeCase::slice_live(&runner, project, &format!("by-object-timelapse-{label}-"));
        let positions: Vec<_> = case
            .native
            .lines()
            .filter(|line| line.starts_with("; TIMELAPSE_SAFE x="))
            .collect();
        assert_eq!(positions.len(), 50, "{label}");
        let expected = if label == "xplorer-near" {
            "; TIMELAPSE_SAFE x=10 y=0 ok=true"
        } else {
            "; TIMELAPSE_SAFE x=0 y=0 ok=false"
        };
        assert!(
            positions.iter().all(|line| *line == expected),
            "{label}: {:?}",
            positions[0]
        );
        case.compare(GenerationMetadata::default());
    }
}

#[test]
fn by_object_header_lists_union_of_all_printed_copies() {
    let native = slice_and_compare(
        include_bytes!("../../../../tests/parity/by-object-wipe-tower/enabled-two-objects.3mf"),
        "by-object-header-union-",
    );
    if native.is_empty() {
        return;
    }
    assert!(native.contains("; filament: 1,2\n"));
}

#[test]
fn by_object_tower_uses_print_wide_order_for_raft_and_flush_infill() {
    for (label, project) in [
        (
            "flush-infill",
            &include_bytes!(
                "../../../../tests/parity/by-object-wipe-tower/xplorer-two-flush-infill.3mf"
            )[..],
        ),
        (
            "xplorer-two-raft",
            &include_bytes!("../../../../tests/parity/by-object-wipe-tower/xplorer-two-raft.3mf")[..],
        ),
        (
            "mytoolchanger-two-raft",
            &include_bytes!(
                "../../../../tests/parity/by-object-wipe-tower/mytoolchanger-two-raft.3mf"
            )[..],
        ),
    ] {
        slice_and_compare(project, &format!("by-object-tower-order-{label}-"));
    }
}

#[cfg(target_os = "linux")]
#[test]
fn by_object_saved_change_timelapse_mismatch_matches_native() {
    use std::{fs, path::Path};

    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("by-object-change-timelapse-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = include_bytes!(
        "../../../../tests/parity/by-object-wipe-tower/x1c-change-timelapse-by-object.3mf"
    );
    let mut codes = [None, None];
    for (index, (engine, bin)) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ]
    .into_iter()
    .enumerate()
    {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("input.3mf"), input).unwrap();
        codes[index] = crate::case_support::invoke_cli(
            bin,
            &cwd,
            &["--slice", "0", "--outputdir", ".", "input.3mf"],
        );
    }
    assert_eq!(codes[0], Some(156), "{root:?}");
    assert_eq!(codes[1], codes[0], "{root:?}");
    let native = root.join("native");
    let ares = root.join("ares");
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(ares.join(channel)).unwrap(),
            fs::read(native.join(channel)).unwrap(),
            "{channel}: {root:?}"
        );
    }
    assert_eq!(
        fs::read(native.join("stderr.log")).unwrap(),
        b"Error: WipeTowerIntegration::append_tcr was asked to do a toolchange it didn't expect.\n"
    );
    let normalize = crate::native_wall_clock::result_comparison_bytes;
    assert_eq!(
        normalize(&fs::read(ares.join("cwd/result.json")).unwrap()),
        normalize(&fs::read(native.join("cwd/result.json")).unwrap()),
        "result.json: {root:?}"
    );
}

#[test]
fn by_object_ignores_saved_custom_filament_change_and_tower() {
    let native = slice_and_compare(
        include_bytes!(
            "../../../../tests/parity/by-object-wipe-tower/x1c-cube-tool-change-after-delete-2-gui-by-object.3mf"
        ),
        "by-object-saved-custom-change-",
    );
    if native.is_empty() {
        return;
    }
    assert!(native.contains("; filament: 1\n"));
    assert!(!native.contains("; filament: 1,2\n"));
    assert!(!native.contains("; WIPE_TOWER_START\n"));
}
