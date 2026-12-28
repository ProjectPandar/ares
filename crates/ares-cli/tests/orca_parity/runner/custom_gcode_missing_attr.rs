//! A missing required XML attribute in `Metadata/custom_gcodes_per_print_z.xml` fails project
//! load with `CLI_LOAD_PROJECT_FAILED` (`-6`, exit `250`) and `<path>: No such node (<xmlattr>.color)`
//! on stderr (`bbs_3mf.cpp:3445`, `OrcaSlicer.cpp:1930-1980`).

use std::{fs, path::Path};

use crate::{
    case_support::invoke_cli,
    runner::{OrcaRunner, repo_root},
};

const MISSING_ATTR: &str = "plate-custom-gcodes/missing-attr.3mf";

#[test]
fn missing_custom_gcode_xml_attr_fails_with_model_load_status_like_native() {
    for (label, flags) in [
        ("slice", &["--slice", "0", "--outputdir", "out"][..]),
        ("export-unsliced", &["--export-3mf", "e.3mf"][..]),
        (
            "export-sliced",
            &[
                "--slice",
                "0",
                "--outputdir",
                "out",
                "--export-3mf",
                "e.3mf",
            ][..],
        ),
    ] {
        compare(label, flags);
    }
}

fn compare(label: &str, flags: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner
        .work_dir()
        .join(format!("custom-gcode-missing-attr-{label}"));
    let input = repo_root().join("tests/parity").join(MISSING_ATTR);
    let args = [flags, &[input.to_str().unwrap()]].concat();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for (cwd, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        fs::create_dir_all(cwd).unwrap();
        assert_eq!(invoke_cli(bin, cwd, &args), Some(250), "{label}: {cwd:?}");
    }
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read_to_string(root.join("ares").join(channel)).unwrap(),
            fs::read_to_string(root.join("native").join(channel)).unwrap(),
            "{label}: {channel}"
        );
    }
    assert_eq!(entries(&ares), entries(&native), "{label}: files");
}

fn entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}
