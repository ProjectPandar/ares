use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::runner::OrcaRunner;

use super::support::{
    CUBE_STL, SAVED_PRISM, case_root, compare_orient_parity, compare_parity, saved_input,
    write_cube_stl, write_plain_3mf,
};

fn write_transformed_cube_stl(root: &Path, filename: &str, scale: f64, dz: f64) -> PathBuf {
    let mut text = String::new();
    for line in CUBE_STL.lines() {
        if let Some(rest) = line.strip_prefix("vertex ") {
            let mut coords = rest.split_whitespace().map(|s| s.parse::<f64>().unwrap());
            let x = coords.next().unwrap() * scale;
            let y = coords.next().unwrap() * scale;
            let z = coords.next().unwrap() * scale + dz;
            text.push_str(&format!("vertex {x} {y} {z}\n"));
        } else {
            text.push_str(line);
            text.push('\n');
        }
    }
    let path = root.join(filename);
    fs::write(&path, text).unwrap();
    path
}

fn write_transformed_3mf(
    root: &Path,
    filename: &str,
    src_rel: &str,
    strip_metadata: bool,
    scale: f64,
    dz: f64,
) -> PathBuf {
    let bytes = fs::read(saved_input(src_rel)).unwrap();
    let mut reader = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Vec::new();
    {
        let mut writer = ZipWriter::new(Cursor::new(&mut out));
        let opts = SimpleFileOptions::default();
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            if strip_metadata && name.starts_with("Metadata/") {
                continue;
            }
            let mut buf = Vec::new();
            file.read_to_end(&mut buf).unwrap();
            if name.ends_with(".model") {
                let text = String::from_utf8(buf).unwrap();
                let mut edited = String::with_capacity(text.len());
                let mut rest = text.as_str();
                while let Some(pos) = rest.find("<vertex ") {
                    edited.push_str(&rest[..pos]);
                    let end = rest[pos..].find("/>").unwrap() + pos + 2;
                    let tag = &rest[pos..end];
                    let mut rewritten = String::from("<vertex");
                    for axis in ["x", "y", "z"] {
                        let key = format!("{axis}=\"");
                        let start = tag.find(&key).unwrap() + key.len();
                        let close = tag[start..].find('"').unwrap() + start;
                        let val: f64 = tag[start..close].parse().unwrap();
                        let updated = if axis == "z" {
                            val * scale + dz
                        } else {
                            val * scale
                        };
                        rewritten.push_str(&format!(" {axis}=\"{updated}\""));
                    }
                    rewritten.push_str("/>");
                    edited.push_str(&rewritten);
                    rest = &rest[end..];
                }
                edited.push_str(rest);
                buf = edited.into_bytes();
            }
            writer.start_file(name, opts).unwrap();
            writer.write_all(&buf).unwrap();
        }
        writer.finish().unwrap();
    }
    let path = root.join(filename);
    fs::write(&path, out).unwrap();
    path
}

const ACTIONS: [(&str, &[&str]); 3] = [
    ("export-stl", &["--export-stl", "--outputdir", "out"]),
    ("export-stls", &["--export-stls", "out"]),
    ("info", &["--info"]),
];

#[test]
fn rotations_and_scale_apply_in_order_across_export_stl_and_info() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("rot-scale-fixtures");
    let saved = saved_input(SAVED_PRISM);
    let plain = write_plain_3mf(&root, SAVED_PRISM);
    let stl = write_cube_stl(&root);

    let cases: &[(&str, &[&str])] = &[
        ("rot-z", &["--rotate", "30"]),
        ("rot-x", &["--rotate-x", "15"]),
        ("rot-y", &["--rotate-y", "15"]),
        ("scale", &["--scale", "0.5"]),
        ("rot-scale", &["--rotate", "30", "--scale", "0.5"]),
        ("rot-zx", &["--rotate", "30", "--rotate-x", "15"]),
    ];
    for (src_label, src) in [("saved", &saved), ("plain", &plain), ("stl", &stl)] {
        for (opt_label, opts) in cases {
            for (act_label, action) in ACTIONS {
                compare_parity(
                    &runner,
                    &format!("{src_label}-{act_label}-{opt_label}"),
                    action,
                    opts,
                    std::slice::from_ref(src),
                    0,
                );
            }
        }
    }

    let bed_rot = &[
        "--rotate",
        "30",
        "--printable-area",
        "0x0,150x0,150x150,0x150",
    ];
    for (act_label, action) in ACTIONS {
        compare_parity(
            &runner,
            &format!("saved-{act_label}-rot-bed"),
            action,
            bed_rot,
            std::slice::from_ref(&saved),
            0,
        );
    }
}

#[test]
fn ground_face_options_and_errors_match_native_across_export_stl_and_info() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("ground-fixtures");
    let saved = saved_input(SAVED_PRISM);
    let plain = write_plain_3mf(&root, SAVED_PRISM);
    let stl = write_cube_stl(&root);

    let valid: &[(&str, &[&str])] = &[
        ("largest", &["--ground-largest-face"]),
        ("normal", &["--ground-face-normal", "1,0,0"]),
        ("point", &["--ground-face-point", "20,10,5"]),
        (
            "rotx-largest",
            &["--rotate-x", "90", "--ground-largest-face"],
        ),
    ];
    for (src_label, src) in [("saved", &saved), ("plain", &plain), ("stl", &stl)] {
        for (opt_label, opts) in valid {
            for (act_label, action) in ACTIONS {
                compare_parity(
                    &runner,
                    &format!("{src_label}-{act_label}-ground-{opt_label}"),
                    action,
                    opts,
                    std::slice::from_ref(src),
                    0,
                );
            }
        }
    }

    let invalid: &[(&str, &[&str])] = &[
        ("bad-normal", &["--ground-face-normal", "bad"]),
        ("miss-point", &["--ground-face-point", "999,999,999"]),
    ];
    for (src_label, src) in [("saved", &saved), ("stl", &stl)] {
        for (opt_label, opts) in invalid {
            for (act_label, action) in ACTIONS {
                compare_parity(
                    &runner,
                    &format!("{src_label}-{act_label}-{opt_label}"),
                    action,
                    opts,
                    std::slice::from_ref(src),
                    254,
                );
            }
        }
    }
}

#[test]
fn ensure_on_bed_orient_and_convert_unit_match_native_across_export_stl_and_info() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("place-unit-fixtures");
    let saved = saved_input(SAVED_PRISM);
    let plain = write_plain_3mf(&root, SAVED_PRISM);
    let stl = write_cube_stl(&root);

    let flt_saved = write_transformed_3mf(&root, "flt-saved.3mf", SAVED_PRISM, false, 1.0, 15.0);
    let flt_plain = write_transformed_3mf(&root, "flt-plain.3mf", SAVED_PRISM, true, 1.0, 15.0);
    let flt_stl = write_transformed_cube_stl(&root, "flt-cube.stl", 1.0, 10.0);
    for (src_label, src) in [
        ("saved", &flt_saved),
        ("plain", &flt_plain),
        ("stl", &flt_stl),
    ] {
        for (act_label, action, opts) in [
            (
                "export-stl",
                &["--export-stl", "--outputdir", "out"][..],
                &["--arrange", "0", "--ensure-on-bed"][..],
            ),
            (
                "export-stls",
                &["--export-stls", "out"][..],
                &["--arrange", "0", "--ensure-on-bed"][..],
            ),
            ("info", &["--info"][..], &["--ensure-on-bed"][..]),
        ] {
            compare_parity(
                &runner,
                &format!("{src_label}-{act_label}-ensure"),
                action,
                opts,
                std::slice::from_ref(src),
                0,
            );
        }
    }

    for (src_label, src) in [("saved", &saved), ("plain", &plain), ("stl", &stl)] {
        compare_parity(
            &runner,
            &format!("{src_label}-info-orient0"),
            &["--info"],
            &["--orient", "0"],
            std::slice::from_ref(src),
            0,
        );
        for (act_label, action) in ACTIONS {
            compare_orient_parity(
                &runner,
                &format!("{src_label}-{act_label}-orient1"),
                action,
                &["--orient", "1"],
                std::slice::from_ref(src),
                0,
            );
        }
    }

    let tiny_saved = write_transformed_3mf(&root, "tiny-saved.3mf", SAVED_PRISM, false, 0.001, 0.0);
    let tiny_plain = write_transformed_3mf(&root, "tiny-plain.3mf", SAVED_PRISM, true, 0.001, 0.0);
    let tiny_stl = write_transformed_cube_stl(&root, "tiny-cube.stl", 0.001, 0.0);
    for (src_label, src) in [
        ("saved", &tiny_saved),
        ("plain", &tiny_plain),
        ("stl", &tiny_stl),
    ] {
        for (act_label, action) in ACTIONS {
            compare_parity(
                &runner,
                &format!("{src_label}-{act_label}-convert-unit"),
                action,
                &["--convert-unit", "--scale", "0.5"],
                std::slice::from_ref(src),
                0,
            );
        }
    }
}
