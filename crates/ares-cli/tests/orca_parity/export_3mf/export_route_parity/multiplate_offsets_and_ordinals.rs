//! Parity coverage for multi-plate `source_offset_x/y/z` seeding
//! (`bbs_3mf.cpp:5346-5374`) and selected-plate fallback submodel backup
//! ordinals (`Model.cpp:747-760`, `bbs_3mf.cpp:7354-7363`).
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{compare_3mf_export, run_side};
use crate::{
    case_support::export_3mf_sliced::compare_sliced_archives,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

fn strip_source_offsets(xml: &str) -> String {
    xml.lines()
        .filter(|line| !line.contains("source_offset_"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

fn shift_xy_vertices(xml: &str, dx: f64, dy: f64) -> String {
    let mut out = String::with_capacity(xml.len());
    for line in xml.lines() {
        if let (Some(x_start), Some(y_start), Some(z_start)) =
            (line.find(" x=\""), line.find(" y=\""), line.find(" z=\""))
        {
            let x_val_start = x_start + 4;
            let x_val_end = x_val_start + line[x_val_start..].find('"').unwrap();
            let y_val_start = y_start + 4;
            let y_val_end = y_val_start + line[y_val_start..].find('"').unwrap();
            let x: f64 = line[x_val_start..x_val_end].parse().unwrap();
            let y: f64 = line[y_val_start..y_val_end].parse().unwrap();
            out.push_str(&line[..x_val_start]);
            out.push_str(&(x + dx).to_string());
            out.push_str(&line[x_val_end..y_val_start]);
            out.push_str(&(y + dy).to_string());
            out.push_str(&line[y_val_end..z_start]);
            out.push_str(&line[z_start..]);
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

fn strip_uuids(xml: &str) -> String {
    let mut rest = xml;
    let mut out = String::with_capacity(xml.len());
    while let Some(pos) = rest.find(" p:UUID=\"") {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 9..];
        let end = after.find('"').unwrap();
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

fn rewrite_archive(
    src: &[u8],
    mut transform: impl FnMut(&str, Vec<u8>) -> Vec<(String, Vec<u8>)>,
) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(src)).unwrap();
    let mut out = Vec::new();
    {
        let mut writer = ZipWriter::new(Cursor::new(&mut out));
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();
            for (new_name, new_bytes) in transform(&name, bytes) {
                writer
                    .start_file(new_name, SimpleFileOptions::default())
                    .unwrap();
                writer.write_all(&new_bytes).unwrap();
            }
        }
        writer.finish().unwrap();
    }
    out
}

fn compare_sliced_saved(
    root: &Path,
    runner: &OrcaRunner,
    case: &str,
    selector: &str,
    input: &[u8],
) -> Vec<String> {
    let argv: Vec<String> = ["--slice", selector, "--export-3mf", "out.3mf", "saved.3mf"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let files = [("saved.3mf", input)];
    let base = root.join(case);
    let (native, native_dir) = run_side(&base, "native", runner.bin(), &argv, &files);
    assert!(
        native.status.success(),
        "Native {case}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = run_side(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        &files,
    );
    assert!(
        ares.status.success(),
        "Ares {case}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_sliced_archives(&native_dir.join("out.3mf"), &ares_dir.join("out.3mf"));
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json differs for {case}"
    );
    let mut archive =
        ZipArchive::new(Cursor::new(fs::read(ares_dir.join("out.3mf")).unwrap())).unwrap();
    (0..archive.len())
        .map(|i| archive.by_index(i).unwrap().name().to_owned())
        .collect()
}

#[test]
fn multiplate_fresh_split_meshes_seed_source_offsets_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("multiplate-source-offsets");
    let src =
        fs::read(repo_root().join("tests/parity/custom-gcode-overview/two-plates.3mf")).unwrap();
    let shifted = rewrite_archive(&src, |name, bytes| match name {
        "3D/Objects/cube10.stl_1.model" => {
            let xml = String::from_utf8(bytes).unwrap();
            vec![(
                name.to_owned(),
                shift_xy_vertices(&xml, 10.0, 20.0).into_bytes(),
            )]
        }
        "Metadata/model_settings.config" => {
            let xml = String::from_utf8(bytes).unwrap();
            vec![(name.to_owned(), strip_source_offsets(&xml).into_bytes())]
        }
        _ => vec![(name.to_owned(), bytes)],
    });

    compare_3mf_export(
        &root,
        &runner,
        "unsliced-arr0",
        &["--arrange", "0"],
        &[("saved.3mf", &shifted)],
    );
    compare_sliced_saved(&root, &runner, "slice0", "0", &shifted);
    compare_sliced_saved(&root, &runner, "slice2", "2", &shifted);
}

#[test]
fn multiplate_slice_selection_without_restored_uuids_uses_selected_backup_ordinal() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("multiplate-submodel-ordinals");
    let src =
        fs::read(repo_root().join("tests/parity/custom-gcode-overview/two-plates.3mf")).unwrap();

    let no_uuid = rewrite_archive(&src, |name, bytes| match name {
        "3D/3dmodel.model" => {
            let xml = String::from_utf8(bytes).unwrap();
            vec![(name.to_owned(), strip_uuids(&xml).into_bytes())]
        }
        _ => vec![(name.to_owned(), bytes)],
    });

    let distinct_no_uuid = rewrite_archive(&src, |name, bytes| match name {
        "3D/Objects/cube10.stl_1.model" => vec![
            ("3D/Objects/obj_a.model".to_owned(), bytes.clone()),
            ("3D/Objects/obj_b.model".to_owned(), bytes),
        ],
        "3D/3dmodel.model" => {
            let xml = strip_uuids(&String::from_utf8(bytes).unwrap());
            let xml = xml.replacen(
                "/3D/Objects/cube10.stl_1.model",
                "/3D/Objects/obj_a.model",
                1,
            );
            let xml = xml.replacen(
                "/3D/Objects/cube10.stl_1.model",
                "/3D/Objects/obj_b.model",
                1,
            );
            vec![(name.to_owned(), xml.into_bytes())]
        }
        "3D/_rels/3dmodel.model.rels" => {
            let xml = String::from_utf8(bytes)
                .unwrap()
                .replace("/3D/Objects/cube10.stl_1.model", "/3D/Objects/obj_a.model")
                .replace(
                    "</Relationships>",
                    "<Relationship Target=\"/3D/Objects/obj_b.model\" Id=\"rel-2\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/></Relationships>",
                );
            vec![(name.to_owned(), xml.into_bytes())]
        }
        _ => vec![(name.to_owned(), bytes)],
    });

    for (tag, archive) in [
        ("shared-no-uuid", &no_uuid),
        ("distinct-no-uuid", &distinct_no_uuid),
    ] {
        compare_sliced_saved(&root, &runner, &format!("{tag}-s0"), "0", archive);
        compare_sliced_saved(&root, &runner, &format!("{tag}-s1"), "1", archive);
        let members = compare_sliced_saved(&root, &runner, &format!("{tag}-s2"), "2", archive);
        assert!(
            members.iter().any(|m| m == "3D/Objects/cube10.stl_1.model"),
            "{tag}-s2 expected 3D/Objects/cube10.stl_1.model, got {members:?}"
        );
    }
}
