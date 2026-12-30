use std::{fs, path::Path};

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::{compare_sliced_archives, invoke, write_saved_input};
use crate::OrcaRunner;

#[test]
fn direct_sliced_export_rejects_newer_project_by_default() {
    check(None, 232);
}

#[test]
fn direct_sliced_export_rejects_newer_project_with_false_flag() {
    check(Some("--allow-newer-file=0"), 232);
}

#[test]
fn direct_sliced_export_allows_newer_project_with_flag() {
    check(Some("--allow-newer-file"), 0);
}

fn check(flag: Option<&str>, expected: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("source/cwd");
    fs::create_dir_all(source.join("out")).unwrap();
    write_saved_input(&runner, &source);
    let project = rewrite_project(&fs::read(source.join("saved.3mf")).unwrap(), |name, xml| {
        if name != "3D/3dmodel.model" {
            return xml.to_owned();
        }
        // 2.5.5 saved projects carry the 2.5.5 metadata version;
        // OrcaSlicer.cpp:1821-1825 rejects a newer 3.5.0 version.
        let tag = r#"<metadata name="OrcaSlicer">"#;
        let start = xml.find(tag).unwrap() + tag.len();
        let end = start + xml[start..].find("</metadata>").unwrap();
        let mut xml = xml.to_owned();
        xml.replace_range(start..end, "3.5.0");
        xml
    });
    let mut argv = vec!["--slice", "1", "--export-3mf", "export.3mf"];
    argv.extend(flag);
    argv.push("saved.3mf");
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    let variants: [(&Path, &Path); 2] = [
        (runner.bin(), &native),
        (Path::new(env!("CARGO_BIN_EXE_ares")), &ares),
    ];
    for (bin, cwd) in variants {
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("saved.3mf"), &project).unwrap();
        assert_eq!(invoke(bin, cwd, &argv), Some(expected), "{cwd:?}");
        assert_eq!(cwd.join("export.3mf").exists(), expected == 0, "{cwd:?}");
    }
    if expected == 0 {
        compare_sliced_archives(&native.join("export.3mf"), &ares.join("export.3mf"));
    }
}
