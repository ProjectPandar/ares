//! `--load-slicedata` consumption and per-plate fallback on `--slice N --export-3mf`
//! (`OrcaSlicer.cpp:1141-1148,7093-7112,8383-8405`).
#![cfg(target_os = "linux")]

use std::{fs, path::Path};

use serde_json::Value;

use super::options_support::{ARCHIVE, TWO, X1C, args, compare_case, run_bin, stl_inputs};
use crate::{
    cli_retained_input::normalize_generator,
    runner::{OrcaRunner, repo_root},
};

type CacheEntries = Vec<(u32, String, Value)>;
type RawCacheEntries = Vec<(u32, String, Vec<u8>)>;

#[test]
fn load_slicedata_on_saved_and_stl_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("load-slicedata");
    let one = repo_root().join(X1C);
    let one_plain = plain_gcode(&root.join("one-plain"), &[], &one, "1", 1);
    let (one_raw, one_mut) = export_caches(&runner, &root.join("one-seed"), &[], &one, "1", &[1]);
    for selector in ["0", "1"] {
        let case = root.join(format!("one-s{selector}"));
        seed_caches(&case, &one_mut);
        compare_case(
            &runner,
            &case,
            &args(
                &[
                    "--debug",
                    "0",
                    "--load-slicedata",
                    "cache",
                    "--slice",
                    selector,
                ],
                &["--outputdir", "out", "--export-3mf", ARCHIVE],
                &one,
            ),
            (0, &[1], true),
        );
        assert_ne!(
            fs::read(case.join("ares/cwd/out/plate_1.gcode")).unwrap(),
            one_plain,
            "one-s{selector} cache had no effect"
        );
    }
    let raw_case = root.join("one-raw-fallback");
    seed_raw_caches(&raw_case, &one_raw);
    compare_case(
        &runner,
        &raw_case,
        &args(
            &["--debug", "0", "--load-slicedata", "cache", "--slice", "1"],
            &["--outputdir", "out", "--export-3mf", ARCHIVE],
            &one,
        ),
        (0, &[1], true),
    );
    let after_case = root.join("one-after-slice");
    seed_caches(&after_case, &one_mut);
    compare_case(
        &runner,
        &after_case,
        &args(
            &["--debug", "0", "--slice", "1", "--outputdir", "out"],
            &["--export-3mf", ARCHIVE, "--load-slicedata", "cache"],
            &one,
        ),
        (0, &[1], true),
    );
    assert_eq!(
        normalize_generator(
            &fs::read_to_string(after_case.join("ares/cwd/out/plate_1.gcode")).unwrap(),
            "Ares",
        ),
        normalize_generator(&String::from_utf8_lossy(&one_plain), "Ares"),
        "one-after-slice should match plain slice"
    );

    let two = repo_root().join(TWO);
    let two_p1_plain = plain_gcode(&root.join("two-plain"), &[], &two, "0", 1);
    let two_p2_plain = fs::read(root.join("two-plain/ares/cwd/out/plate_2.gcode")).unwrap();
    let (_, two_mut) = export_caches(&runner, &root.join("two-seed"), &[], &two, "0", &[1, 2]);
    for (selector, plates) in [("0", &[1, 2][..]), ("1", &[1][..]), ("2", &[2][..])] {
        let case = root.join(format!("two-s{selector}"));
        seed_caches(&case, &two_mut);
        compare_case(
            &runner,
            &case,
            &args(
                &[
                    "--debug",
                    "0",
                    "--load-slicedata",
                    "cache",
                    "--slice",
                    selector,
                ],
                &["--outputdir", "out", "--export-3mf", ARCHIVE],
                &two,
            ),
            (0, plates, true),
        );
        for plate in plates {
            let actual = fs::read(case.join(format!("ares/cwd/out/plate_{plate}.gcode"))).unwrap();
            let plain = if *plate == 1 {
                &two_p1_plain
            } else {
                &two_p2_plain
            };
            assert_ne!(
                actual, *plain,
                "two-s{selector} plate {plate} cache ignored"
            );
        }
    }
    let mut mixed = two_mut.clone();
    let first = mixed.iter_mut().find(|(plate, _, _)| *plate == 1).unwrap();
    let hash = &mut first.2["layers"][0]["layer_regions"][0]["config_hash"];
    *hash = Value::from(hash.as_u64().unwrap() + 1);
    let fallback = root.join("two-per-plate-fallback");
    seed_caches(&fallback, &mixed);
    compare_case(
        &runner,
        &fallback,
        &args(
            &[
                "--debug",
                "2",
                "--logfile",
                "slice.log",
                "--load-slicedata",
                "cache",
            ],
            &[
                "--slice",
                "0",
                "--outputdir",
                "out",
                "--export-3mf",
                ARCHIVE,
            ],
            &two,
        ),
        (0, &[1, 2], true),
    );
    assert_eq!(
        normalize_generator(
            &fs::read_to_string(fallback.join("ares/cwd/out/plate_1.gcode")).unwrap(),
            "Ares",
        ),
        normalize_generator(&String::from_utf8_lossy(&two_p1_plain), "Ares"),
        "plate 1 fallback should match plain slice"
    );
    assert_ne!(
        fs::read(fallback.join("ares/cwd/out/plate_2.gcode")).unwrap(),
        two_p2_plain
    );
    for side in ["native", "ares"] {
        let log = fs::read_to_string(fallback.join(side).join("cwd/slice.log")).unwrap();
        for expected in [
            "plate 1: load Slicing data error, ret=-56",
            "plate 1: switch normal slicing",
        ] {
            assert!(log.contains(expected), "{side} log missing {expected:?}");
        }
    }

    let (settings, filament, stl) = stl_inputs();
    let presets = [
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
    ];
    let stl_plain = plain_gcode(&root.join("stl-plain"), &presets, &stl, "1", 1);
    let (_, stl_mut) = export_caches(&runner, &root.join("stl-seed"), &presets, &stl, "1", &[1]);
    for (selector, plates) in [("0", &[1][..]), ("1", &[1][..]), ("2", &[][..])] {
        let case = root.join(format!("stl-s{selector}"));
        seed_caches(&case, &stl_mut);
        let mut extra = vec!["--outputdir", "out", "--export-3mf", ARCHIVE];
        extra.extend(presets);
        compare_case(
            &runner,
            &case,
            &args(
                &[
                    "--debug",
                    "0",
                    "--load-slicedata",
                    "cache",
                    "--slice",
                    selector,
                ],
                &extra,
                &stl,
            ),
            (0, plates, true),
        );
        if !plates.is_empty() {
            assert_ne!(
                fs::read(case.join("ares/cwd/out/plate_1.gcode")).unwrap(),
                stl_plain,
                "stl-s{selector} cache had no effect"
            );
        }
    }
}

fn plain_gcode(root: &Path, presets: &[&str], input: &Path, selector: &str, plate: u32) -> Vec<u8> {
    let out = run_bin(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        root,
        "ares",
        &args(
            &["--debug", "0", "--slice", selector, "--outputdir", "out"],
            presets,
            input,
        ),
    );
    assert!(out.status.success(), "plain Ares failed at {root:?}");
    fs::read(root.join(format!("ares/cwd/out/plate_{plate}.gcode"))).unwrap()
}

fn export_caches(
    runner: &OrcaRunner,
    root: &Path,
    presets: &[&str],
    input: &Path,
    selector: &str,
    plates: &[u32],
) -> (RawCacheEntries, CacheEntries) {
    fs::create_dir_all(root.join("native/cwd/out/cache")).unwrap();
    let out = run_bin(
        runner.bin(),
        root,
        "native",
        &args(
            &[
                "--debug",
                "0",
                "--export-slicedata",
                "out/cache",
                "--slice",
                selector,
                "--outputdir",
                "out",
            ],
            presets,
            input,
        ),
    );
    assert!(
        out.status.success(),
        "Native seed export failed at {root:?}"
    );
    let (mut raw_out, mut mut_out) = (Vec::new(), Vec::new());
    for plate in plates {
        let dir = root.join(format!("native/cwd/out/cache/{plate}"));
        let mut names: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        for name in names {
            let raw = fs::read(dir.join(&name)).unwrap();
            let mut val: Value = serde_json::from_slice(&raw).unwrap();
            repair_polylines(&mut val);
            let layers = val["layers"].as_array_mut().unwrap();
            layers.truncate(layers.len() - 2);
            raw_out.push((*plate, name.clone(), raw));
            mut_out.push((*plate, name, val));
        }
    }
    (raw_out, mut_out)
}

fn seed_caches(root: &Path, entries: &[(u32, String, Value)]) {
    for side in ["native", "ares"] {
        for (plate, name, value) in entries {
            let dir = root.join(side).join(format!("cwd/cache/{plate}"));
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(name), serde_json::to_vec(value).unwrap()).unwrap();
        }
    }
}

fn seed_raw_caches(root: &Path, entries: &[(u32, String, Vec<u8>)]) {
    for side in ["native", "ares"] {
        for (plate, name, bytes) in entries {
            let dir = root.join(side).join(format!("cwd/cache/{plate}"));
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(name), bytes).unwrap();
        }
    }
}

fn repair_polylines(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                if key == "polyline"
                    && let Some(points) = child.as_array()
                {
                    let mut flat = Vec::with_capacity(points.len() * 2);
                    for point in points {
                        let coords = point.as_array().unwrap();
                        flat.push(coords[0].clone());
                        flat.push(coords[1].clone());
                    }
                    *child = serde_json::json!({"points": flat, "arc_fitting": []});
                } else {
                    repair_polylines(child);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(repair_polylines),
        _ => {}
    }
}
