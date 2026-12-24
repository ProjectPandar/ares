//! `PrintConfig.cpp:10046-10064`: a thumbnail list with a bad entry fails the load of the preset
//! file, and the log names every kind of error in it (`GCode/Thumbnails.cpp:609-621`).

use serde_json::{Value, json};

use super::*;

#[test]
fn bad_thumbnail_lists_log_every_reason() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("malformed setting file Native unavailable");
        return;
    };
    let extension = " - Some extension in the input is invalid\n";
    let range = " - Input value is out of range\n";
    for (case, thumbnails, reasons) in [
        (
            "extension",
            json!("32x32/NOT_A_FORMAT/PNG"),
            extension.to_owned(),
        ),
        ("no-number", json!("abcx10/PNG"), range.to_owned()),
        (
            "list",
            json!(["32x32/NOPE", "0x1/PNG"]),
            format!("{range}{extension}"),
        ),
        (
            "all",
            json!("32x32/NOPE,0x1/PNG,10x/PNG"),
            format!(
                " - Invalid input format. Expected vector of dimensions in the following format: \
                 \"XxY/EXT, XxY/EXT, ...\"\n{range}{extension}"
            ),
        ),
    ] {
        compare(&runner, case, &thumbnails, &reasons);
    }
}

fn compare(runner: &OrcaRunner, case: &str, thumbnails: &Value, reasons: &str) {
    let root = tempfile::Builder::new()
        .prefix(&format!("bad-thumbnails-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let machine = json!({
        "type": "machine",
        "name": "Invalid thumbnail example",
        "from": "User",
        "version": "2.5.0.0",
        "inherits": "",
        "thumbnails": thumbnails,
    });
    fs::write(root.join("machine.json"), machine.to_string()).unwrap();
    let argv: Vec<OsString> = [
        "--load-settings",
        "../machine.json",
        "--slice",
        "1",
        "--outputdir",
        "out",
        &path("tests/parity/crosshatch-ordering/control.3mf"),
    ]
    .map(OsString::from)
    .into();
    compare_invalid_preset(&root, runner.bin(), &argv);
    let log = fs::read_to_string(root.join("native/cwd/00000.log")).unwrap();
    assert!(
        log.ends_with(&format!(
            "{reasons}operator():Can not load config from file ../machine.json\n"
        )),
        "{root:?}"
    );
}
