use std::io::Read;

use super::support::{Runner, compare, replace_members};

const PLAIN: &[u8] = include_bytes!("../../../../tests/parity/export-stl-plain-raw/plain.3mf");

fn member(input: &[u8], name: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(input)).unwrap();
    let mut bytes = Vec::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    bytes
}

fn mutated_model(input: &[u8], edit: impl FnOnce(String) -> String) -> Vec<u8> {
    let model = String::from_utf8(member(input, "3D/3dmodel.model")).unwrap();
    replace_members(
        input,
        &[("3D/3dmodel.model", Some(edit(model).into_bytes()))],
    )
}

#[test]
fn self_reference_and_three_object_cycle_fail_model_load() {
    let Some(runner) = Runner::from_env("t638-component-cycles") else {
        return;
    };
    let self_reference = mutated_model(PLAIN, |model| {
        model.replacen(
            "</object>",
            "<components><component objectid=\"1\"/></components></object>",
            1,
        )
    });
    let three_cycle = mutated_model(PLAIN, |model| {
        model
            .replacen(
                "</object>",
                "<components><component objectid=\"2\"/></components></object>",
                1,
            )
            .replacen(
                "</resources>",
                "<object id=\"2\"><components><component objectid=\"3\"/></components></object>\
                 <object id=\"3\"><components><component objectid=\"1\"/></components></object>\
                 </resources>",
                1,
            )
    });
    for (label, input) in [
        ("self-reference", &self_reference),
        ("three-cycle", &three_cycle),
    ] {
        for (suffix, args) in [
            ("info", &["--info"][..]),
            ("stl", &["--export-stl"][..]),
            ("3mf", &["--export-3mf", "out.3mf"][..]),
            ("slice", &["--slice", "1", "--outputdir", "out"][..]),
        ] {
            let (native, _) = compare(
                &runner,
                &format!("{label}-{suffix}"),
                ("saved.3mf", input),
                args,
                |_| {},
            );
            assert_eq!(native.code, Some(250), "{label}-{suffix}");
        }
    }
}
