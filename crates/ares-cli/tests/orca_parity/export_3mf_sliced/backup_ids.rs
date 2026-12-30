use std::{fs, path::Path};

use super::{compare_sliced_archives, invoke, write_saved_input};
use crate::{
    OrcaRunner,
    case_support::export_3mf_sliced_rejection::{multiobject_project, rewrite_project},
    runner::repo_root,
};

#[test]
fn cli_saved_sliced_3mf_preserves_nonsequential_object_backup_ids() {
    compare_with_backup_ids([Some(42), Some(17)]);
}

#[test]
fn cli_saved_sliced_3mf_allocates_missing_object_backup_id_after_restored_ids() {
    compare_with_backup_ids([None, Some(42)]);
}

fn compare_with_backup_ids(ids: [Option<u32>; 2]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("source/cwd");
    fs::create_dir_all(source.join("out")).unwrap();
    write_saved_input(&runner, &source);
    let input = multiobject_project(&fs::read(source.join("saved.3mf")).unwrap(), false);
    let input = rewrite_project(&input, |member, xml| {
        if member != "3D/3dmodel.model" {
            return xml.to_owned();
        }
        let mut xml = xml.to_owned();
        for (old, new) in [1, 2].into_iter().zip(ids) {
            let attr = |id: u32| format!(r#" p:UUID="{id:08x}-61cb-4c03-9d28-80fed5dfa1dc""#);
            let old = attr(old);
            assert_eq!(xml.matches(&old).count(), 1);
            xml = xml.replace(&old, &new.map(attr).unwrap_or_default());
        }
        xml
    });
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    let argv = ["--slice", "1", "--export-3mf", "export.3mf", "saved.3mf"];
    for (bin, cwd) in [
        (runner.bin().as_path(), &native),
        (Path::new(env!("CARGO_BIN_EXE_ares")), &ares),
    ] {
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("saved.3mf"), &input).unwrap();
        assert_eq!(invoke(bin, cwd, &argv), Some(0), "{}", cwd.display());
    }
    compare_sliced_archives(&native.join("export.3mf"), &ares.join("export.3mf"));
}

#[test]
fn saved_sliced_plate_missing_backup_id_starts_after_full_project_max() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let saved =
        fs::read(repo_root().join("tests/parity/custom-gcode-overview/two-plates.3mf")).unwrap();
    for (label, removed, slice) in [
        ("plate1-missing", "00000001", "1"),
        ("plate2-missing", "00000003", "2"),
    ] {
        let input = rewrite_project(&saved, |member, xml| {
            if member != "3D/3dmodel.model" {
                return xml.to_owned();
            }
            let attr = format!(" p:UUID=\"{removed}-61cb-4c03-9d28-80fed5dfa1dc\"");
            assert_eq!(xml.matches(&attr).count(), 1);
            xml.replace(&attr, "")
        });
        for arrange in ["0", "1"] {
            let root = runner.work_dir().join(format!("{label}-arrange-{arrange}"));
            let argv = [
                "--slice",
                slice,
                "--arrange",
                arrange,
                "--export-3mf",
                "export.3mf",
                "saved.3mf",
            ];
            for (name, bin) in [
                ("native", runner.bin().as_path()),
                ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
            ] {
                let cwd = root.join(name).join("cwd");
                fs::create_dir_all(cwd.join("out")).unwrap();
                fs::write(cwd.join("saved.3mf"), &input).unwrap();
                assert_eq!(invoke(bin, &cwd, &argv), Some(0), "{}", cwd.display());
            }
            compare_sliced_archives(
                &root.join("native/cwd/export.3mf"),
                &root.join("ares/cwd/export.3mf"),
            );
        }
    }
}

#[test]
fn saved_sliced_repetitions_number_missing_ids_in_write_order() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let saved =
        fs::read(repo_root().join("tests/parity/custom-gcode-overview/two-plates.3mf")).unwrap();
    for (label, removed) in [
        ("full", Vec::new()),
        ("nofirst", vec!["00000001"]),
        ("none", vec!["00000001", "00000003"]),
    ] {
        let input = rewrite_project(&saved, |member, xml| {
            if member != "3D/3dmodel.model" {
                return xml.to_owned();
            }
            let mut xml = xml.to_owned();
            for id in &removed {
                let attr = format!(" p:UUID=\"{id}-61cb-4c03-9d28-80fed5dfa1dc\"");
                assert_eq!(xml.matches(&attr).count(), 1);
                xml = xml.replace(&attr, "");
            }
            xml
        });
        let root = runner.work_dir().join(format!("repetitions-{label}"));
        let argv = [
            "--slice",
            "1",
            "--repetitions",
            "2",
            "--export-3mf",
            "export.3mf",
            "saved.3mf",
        ];
        for (name, bin) in [
            ("native", runner.bin().as_path()),
            ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
        ] {
            let cwd = root.join(name).join("cwd");
            fs::create_dir_all(cwd.join("out")).unwrap();
            fs::write(cwd.join("saved.3mf"), &input).unwrap();
            assert_eq!(invoke(bin, &cwd, &argv), Some(0), "{}", cwd.display());
        }
        compare_sliced_archives(
            &root.join("native/cwd/export.3mf"),
            &root.join("ares/cwd/export.3mf"),
        );
    }
}

fn compare_export_fixture(fixture: &str, args: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = fs::read(
        repo_root()
            .join("tests/parity/backup-id-edges")
            .join(fixture),
    )
    .unwrap();
    let root = runner
        .work_dir()
        .join(format!("backup-edge-{fixture}-{}", args.join("-")));
    let mut argv: Vec<&str> = args.to_vec();
    argv.extend(["--export-3mf", "export.3mf", "saved.3mf"]);
    for (name, bin) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        let cwd = root.join(name).join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("saved.3mf"), &input).unwrap();
        assert_eq!(invoke(bin, &cwd, &argv), Some(0), "{}", cwd.display());
    }
    let native = root.join("native/cwd/export.3mf");
    let ares = root.join("ares/cwd/export.3mf");
    if args.contains(&"--slice") {
        compare_sliced_archives(&native, &ares);
    } else {
        super::comparator::compare_contents(
            super::comparator::read_members(&native),
            super::comparator::read_members(&ares),
        );
    }
}

#[test]
fn same_backup_id_objects_export_matches_native() {
    compare_export_fixture("cut3-same.3mf", &[]);
    compare_export_fixture("cut3-same.3mf", &["--slice", "1"]);
    compare_export_fixture("cut3-same.3mf", &["--arrange", "1", "--slice", "0"]);
    compare_export_fixture("cut3-same.3mf", &["--repetitions", "3", "--slice", "1"]);
}

#[test]
fn repetitions_export_uses_arranged_copy_count_like_native() {
    compare_export_fixture("border-asis.3mf", &["--repetitions", "2", "--slice", "2"]);
    compare_export_fixture("border-mid2.3mf", &["--repetitions", "2", "--slice", "2"]);
    compare_export_fixture("two-asis.3mf", &["--repetitions", "3", "--slice", "1"]);
    compare_export_fixture("two-asis.3mf", &["--repetitions", "2", "--slice", "2"]);
    compare_export_fixture("second-asis.3mf", &["--repetitions", "3", "--slice", "1"]);
}
