use std::{fs, path::Path};

use super::{
    super::{super::cli_no_check::run, ARCHIVE, archive_members},
    multi_stl_overflow::{box_stl, mk4_preset_args, verify_native_reslice},
};
use crate::{
    golden::{GeneratorKind, normalize_one_generator_line},
    runner::OrcaRunner,
};

#[test]
fn five_stls_overflow_slice_one_exports_plate_one_sliced_and_plate_two_unsliced() {
    check("ovf2-s1", 5, "1", 2, &[1]);
}

#[test]
fn five_stls_overflow_slice_two_exports_plate_one_unsliced_and_plate_two_sliced() {
    check("ovf2-s2", 5, "2", 2, &[2]);
}

#[test]
fn five_stls_overflow_slice_all_advances_plate_two_object_ids() {
    check("ovf2-s0", 5, "0", 2, &[1, 2]);
}

#[test]
fn five_stls_overflow_slice_out_of_range_exports_both_plates_unsliced() {
    check("ovf2-s3", 5, "3", 2, &[]);
}

fn check(label: &str, count: usize, slice_arg: &str, expected_plates: usize, sliced: &[u32]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner
        .work_dir()
        .join(format!("multi-stl-selected-{label}"));
    fs::create_dir_all(&root).unwrap();
    let stl_path = root.join("box90.stl");
    fs::write(&stl_path, box_stl(90.0, 90.0, 10.0)).unwrap();

    let mut args = mk4_preset_args();
    args.extend([
        "--arrange".into(),
        "1".into(),
        "--slice".into(),
        slice_arg.into(),
        "--export-3mf".into(),
        ARCHIVE.into(),
    ]);
    for _ in 0..count {
        args.push(stl_path.clone().into_os_string());
    }

    let native = run(runner.bin(), &root, "native", &args);
    let actual = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(actual.status.code(), Some(0), "{root:?}");

    let native_3mf = root.join("native/cwd").join(ARCHIVE);
    let actual_3mf = root.join("ares/cwd").join(ARCHIVE);
    let expected_members = archive_members(&native_3mf);
    let actual_members = archive_members(&actual_3mf);

    assert_eq!(
        plate_artifacts(&actual_members),
        plate_artifacts(&expected_members),
        "{root:?}"
    );

    let expected_ms = member_str(&expected_members, "Metadata/model_settings.config", &root);
    let actual_ms = member_str(&actual_members, "Metadata/model_settings.config", &root);
    assert_eq!(
        expected_ms.matches("<plate>").count(),
        expected_plates,
        "{root:?}"
    );
    let plates_tail = |xml: &str| xml[xml.find("<plate>").unwrap()..].to_owned();
    assert_eq!(
        plates_tail(&actual_ms),
        plates_tail(&expected_ms),
        "{root:?}"
    );

    let expected_model = member_str(&expected_members, "3D/3dmodel.model", &root);
    let actual_model = member_str(&actual_members, "3D/3dmodel.model", &root);
    assert_eq!(
        actual_model.matches("<item ").count(),
        expected_model.matches("<item ").count(),
        "{root:?}"
    );
    assert_eq!(actual_model.matches("<item ").count(), count, "{root:?}");

    for &plate in sliced {
        let json_name = format!("Metadata/plate_{plate}.json");
        assert_eq!(
            member_str(&actual_members, &json_name, &root),
            member_str(&expected_members, &json_name, &root),
            "{root:?} ({json_name})"
        );
        let gcode_name = format!("Metadata/plate_{plate}.gcode");
        assert_eq!(
            normalize_one_generator_line(
                member(&actual_members, &gcode_name, &root),
                GeneratorKind::Ares
            )
            .unwrap(),
            normalize_one_generator_line(
                member(&expected_members, &gcode_name, &root),
                GeneratorKind::Orca
            )
            .unwrap(),
            "{root:?} ({gcode_name})"
        );
    }

    if !sliced.is_empty() {
        let expected_si = member_str(&expected_members, "Metadata/slice_info.config", &root);
        let actual_si = member_str(&actual_members, "Metadata/slice_info.config", &root);
        assert_eq!(
            actual_si.matches("<plate>").count(),
            expected_si.matches("<plate>").count(),
            "{root:?}"
        );
        for &plate in sliced {
            let needle = format!("<metadata key=\"index\" value=\"{plate}\"/>");
            assert!(
                actual_si.contains(&needle) && expected_si.contains(&needle),
                "{root:?}: missing {needle}"
            );
        }
    }

    verify_native_reslice(
        runner.bin(),
        &root,
        &native_3mf,
        &actual_3mf,
        expected_plates,
    );
}

fn member<'a>(members: &'a [(String, Vec<u8>)], name: &str, root: &Path) -> &'a [u8] {
    members
        .iter()
        .find(|(entry, _)| entry == name)
        .map(|(_, bytes)| bytes.as_slice())
        .unwrap_or_else(|| panic!("missing {name} in {root:?}"))
}

fn member_str(members: &[(String, Vec<u8>)], name: &str, root: &Path) -> String {
    std::str::from_utf8(member(members, name, root))
        .unwrap()
        .to_owned()
}

fn plate_artifacts(members: &[(String, Vec<u8>)]) -> Vec<&str> {
    let mut names = members
        .iter()
        .map(|(name, _)| name.as_str())
        .filter(|name| {
            name.starts_with("Metadata/plate_")
                && (name.ends_with(".gcode")
                    || name.ends_with(".gcode.md5")
                    || name.ends_with(".json"))
        })
        .collect::<Vec<_>>();
    names.sort_unstable();
    names
}
