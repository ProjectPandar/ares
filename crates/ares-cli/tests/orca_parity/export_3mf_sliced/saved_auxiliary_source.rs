use std::{fs, path::Path};

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::{
    GCODE, comparator, invoke,
    saved_part_provenance::part_provenance,
    saved_support_blocker::{BLOCKER_MESH, add_support_blocker},
    saved_support_enforcer::add_support_enforcer,
};
use crate::OrcaRunner;

const SETTINGS: &str = "Metadata/model_settings.config";
const SOURCE: &str = concat!(
    r#"<metadata key="source_file" value="parts/helper.stl"/>"#,
    r#"<metadata key="source_object_id" value="7"/>"#,
    r#"<metadata key="source_volume_id" value="12"/>"#,
    r#"<metadata key="source_offset_x" value="-1.25"/>"#,
    r#"<metadata key="source_offset_y" value="2.5"/>"#,
    r#"<metadata key="source_offset_z" value="0.0625"/>"#,
);

#[test]
fn sliced_modifier_retains_loaded_source() {
    check(
        "modifier_part",
        include_bytes!("../../../../../tests/parity/modifier-bottom-shell/arachne-one.3mf"),
    );
}

#[test]
fn sliced_negative_volume_retains_loaded_source() {
    check(
        "negative_part",
        include_bytes!("../../../../../tests/parity/seam-paint-volumes/x1c-hole-plain.3mf"),
    );
}

#[test]
fn sliced_support_enforcer_retains_loaded_source() {
    let fixture = include_bytes!(
        "../../../../../tests/parity/support-enforcer-sliced/x1c-wedge-support-enabled.3mf"
    );
    check("support_enforcer", &add_support_enforcer(fixture));
}

#[test]
fn sliced_support_blocker_retains_loaded_source() {
    let fixture = include_bytes!(
        "../../../../../tests/parity/support-blocker-sliced/x1c-porch-support-enabled.3mf"
    );
    check(
        "support_blocker",
        &add_support_blocker(fixture, BLOCKER_MESH),
    );
}

fn auxiliary<'a>(xml: &'a str, subtype: &str) -> &'a str {
    let marker = format!(r#"subtype="{subtype}""#);
    let at = xml.find(&marker).unwrap();
    let start = xml[..at].rfind("<part ").unwrap();
    let end = at + xml[at..].find("</part>").unwrap() + "</part>".len();
    &xml[start..end]
}

fn check(subtype: &str, fixture: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join(format!("sliced-source-{subtype}"));
    let source = root.join("resave/cwd");
    fs::create_dir_all(&source).unwrap();
    let edited = rewrite_project(fixture, |name, xml| {
        if name != SETTINGS {
            return xml.to_owned();
        }
        let part = auxiliary(xml, subtype);
        let sourced = part.replace("</part>", &format!("{SOURCE}</part>"));
        xml.replacen(part, &sourced, 1)
    });
    fs::write(source.join("fixture.3mf"), edited).unwrap();
    let args = ["--arrange", "0", "--export-3mf", "saved.3mf", "fixture.3mf"];
    assert_eq!(invoke(runner.bin(), &source, &args), Some(0), "{root:?}");
    let saved = source.join("saved.3mf");
    let settings = comparator::read_members(&saved)
        .into_iter()
        .find(|entry| entry.name == SETTINGS)
        .unwrap();
    let part = auxiliary(std::str::from_utf8(&settings.bytes).unwrap(), subtype);
    let fields = part_provenance(part.as_bytes());
    assert_eq!(fields.len(), 6);
    assert_eq!(fields["source_file"], "helper.stl");
    let export = |bin: &Path, label: &str| {
        let cwd = root.join(label).join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::copy(&saved, cwd.join("input.3mf")).unwrap();
        let argv = [
            "--slice",
            "1",
            "--arrange",
            "0",
            "--export-3mf",
            "export.3mf",
            "input.3mf",
        ];
        assert_eq!(invoke(bin, &cwd, &argv), Some(0), "{cwd:?}");
        let members = comparator::read_members(&cwd.join("export.3mf"));
        assert!(members.iter().any(|entry| entry.name == GCODE));
        members
    };
    let native = export(runner.bin(), "native");
    let ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    comparator::compare_members(native, ares);
}
