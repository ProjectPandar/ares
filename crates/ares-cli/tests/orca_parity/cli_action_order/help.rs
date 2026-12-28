use crate::runner::OrcaRunner;

use super::support::{ares_bin, compare_files, copy_fixture, copy_stl_fixture, run_side, save_mk4};

#[test]
fn help_after_failed_slice_and_info_order_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (root, saved) = save_mk4(&runner);
    for (name, args, expect_help) in [
        (
            "help-before-fail",
            vec![
                "--debug",
                "0",
                "--mtcpp",
                "1",
                "--help",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            true,
        ),
        (
            "help-after-fail",
            vec![
                "--debug",
                "0",
                "--mtcpp",
                "1",
                "--slice",
                "1",
                "--help",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            false,
        ),
    ] {
        let native = run_side(
            runner.bin(),
            &root.join(format!("{name}-native")),
            &args,
            &|cwd| copy_fixture(cwd, &saved),
        );
        let ares = run_side(
            ares_bin(),
            &root.join(format!("{name}-ares")),
            &args,
            &|cwd| copy_fixture(cwd, &saved),
        );
        assert_eq!(native.code, Some(197), "{name}: {root:?}");
        assert_eq!(ares.code, native.code, "{name}: {root:?}");
        assert_eq!(ares.stderr, native.stderr, "{name}: {root:?}");
        assert_eq!(
            ares.stdout
                .windows(11)
                .any(|window| window == b"Usage: orca-slicer"),
            expect_help,
            "{name}"
        );
        assert_eq!(
            ares.stdout
                .ends_with(b"run found error, return -59, exit...\n"),
            native
                .stdout
                .ends_with(b"run found error, return -59, exit...\n"),
            "{name}"
        );
        compare_files(&native.files, &ares.files, &root);
    }
    for (name, args) in [
        (
            "info-help",
            vec![
                "--debug",
                "0",
                "--info",
                "--help",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--arrange",
                "0",
                "--load-settings",
                "machine.json;process.json",
                "--load-filaments",
                "filament.json",
                "first.stl",
            ],
        ),
        (
            "help-info",
            vec![
                "--debug",
                "0",
                "--help",
                "--info",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--arrange",
                "0",
                "--load-settings",
                "machine.json;process.json",
                "--load-filaments",
                "filament.json",
                "first.stl",
            ],
        ),
    ] {
        let native = run_side(
            runner.bin(),
            &root.join(format!("{name}-native")),
            &args,
            &copy_stl_fixture,
        );
        let ares = run_side(
            ares_bin(),
            &root.join(format!("{name}-ares")),
            &args,
            &copy_stl_fixture,
        );
        assert_eq!(native.code, Some(0), "{name}: {root:?}");
        assert_eq!(ares.code, native.code, "{name}: {root:?}");
        assert_eq!(ares.stderr, native.stderr, "{name}: {root:?}");
        let pos =
            |bytes: &[u8], needle: &[u8]| bytes.windows(needle.len()).position(|w| w == needle);
        let info_native = pos(&native.stdout, b"[first.stl]").unwrap();
        let help_native = pos(&native.stdout, b"Usage").unwrap();
        let info_ares = pos(&ares.stdout, b"[first.stl]").unwrap();
        let help_ares = pos(&ares.stdout, b"Usage").unwrap();
        assert_eq!(info_native < help_native, info_ares < help_ares, "{name}");
        compare_files(&native.files, &ares.files, &root);
    }
}
