use std::fs;
use std::io::{Cursor, Read as _, Write as _};
use std::path::Path;

use ares_core::{ConfigOverrides, PlaterSession};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use super::super::saved_multi_object::check;
use super::super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, golden, runner::repo_root};

const BASE: &str = "tests/parity/saved-nonordinary-volumes/modifier.3mf";
const MODIFIER: &str = "tests/parity/saved-precise-seam-volumes/dormant.3mf";
const NEGATIVE: &str = "tests/parity/saved-nonordinary-volumes/negative.3mf";
const ENFORCER: &str = "tests/parity/saved-nonordinary-volumes/enforcer.3mf";
const BLOCKER: &str = "tests/parity/saved-nonordinary-volumes/blocker.3mf";

#[test]
fn saved_cli_combined_volumes_and_painted_facets_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = combined_fixture();
    check(&runner, &runner.work_dir().join("combined-cli"), &input);
}

#[test]
fn scene_save_combined_volumes_and_painted_facets_matches_native_and_reslices() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let input = combined_fixture();
    fs::write(root.join("input.3mf"), &input).unwrap();
    let saved = PlaterSession::load(input.clone())
        .unwrap()
        .save_project(&ConfigOverrides::default())
        .unwrap_or_else(|error| panic!("save_project in {root:?}: {error}"));
    fs::write(root.join("saved.3mf"), &saved).unwrap();
    let native_reference = native_export(&runner, root, "input.3mf", "native-reference");
    write_archive(&root.join("native-reference.3mf"), &native_reference);
    let native_reference_reexport = native_export(
        &runner,
        root,
        "native-reference.3mf",
        "native-reference-reexport",
    );
    let native_saved = native_export(&runner, root, "saved.3mf", "native-saved");
    // Native composes source transforms into part matrices on export; compare
    // exports at the same composition step rather than across generations.
    compare_archive_members(
        &native_reference_reexport,
        &native_saved,
        &root.join("saved.3mf"),
    );

    let reopened = PlaterSession::load(saved.clone()).unwrap();
    let resaved = reopened.save_project(&ConfigOverrides::default()).unwrap();
    fs::write(root.join("resaved.3mf"), &resaved).unwrap();
    let native_resaved = native_export(&runner, root, "resaved.3mf", "native-resaved");
    write_archive(&root.join("native-saved.3mf"), &native_saved);
    let native_saved_reexport =
        native_export(&runner, root, "native-saved.3mf", "native-saved-reexport");
    compare_archive_members(
        &native_saved_reexport,
        &native_resaved,
        &root.join("resaved.3mf"),
    );
    compare_cli_slices(&runner, root);
}

fn write_archive(path: &Path, members: &[(String, Vec<u8>)]) {
    let mut writer = ZipWriter::new(fs::File::create(path).unwrap());
    for (name, bytes) in members {
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap();
}

fn native_export(
    runner: &OrcaRunner,
    root: &Path,
    input: &str,
    label: &str,
) -> Vec<(String, Vec<u8>)> {
    let cwd = root.join(label);
    fs::create_dir_all(&cwd).unwrap();
    fs::copy(root.join(input), cwd.join("input.3mf")).unwrap();
    let result = crate::runner::native_command::output(
        std::process::Command::new(runner.bin())
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--arrange", "0", "--export-3mf", "export.3mf", "input.3mf"]),
    );
    assert!(
        result.status.success(),
        "Native export failed in {cwd:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    archive_members(&cwd.join("export.3mf"))
}

fn compare_cli_slices(runner: &OrcaRunner, root: &Path) {
    let native_dir = root.join("native-slice");
    fs::create_dir_all(&native_dir).unwrap();
    let native = crate::runner::native_command::output(
        std::process::Command::new(runner.bin())
            .current_dir(root)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--slice", "0", "--outputdir"])
            .arg(&native_dir)
            .arg(root.join("saved.3mf")),
    );
    assert!(
        native.status.success(),
        "Native slice failed in {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares_dir = root.join("ares-slice");
    fs::create_dir_all(&ares_dir).unwrap();
    let ares = std::process::Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(root)
        .args(["--slice", "0", "--outputdir"])
        .arg(&ares_dir)
        .arg(root.join("saved.3mf"))
        .output()
        .unwrap();
    assert!(
        ares.status.success(),
        "Ares slice failed in {root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    let native_gcode = fs::read(native_dir.join("plate_1.gcode")).unwrap();
    let ares_gcode = fs::read(ares_dir.join("plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
        .unwrap_or_else(|error| panic!("saved slice differs in {root:?}: {error}"));
}

fn combined_fixture() -> Vec<u8> {
    let base = archive(BASE);
    let modifier = model(MODIFIER, "3D/Objects/modifier.model");
    let negative = model(NEGATIVE, "3D/Objects/negative.model");
    let enforcer = model(ENFORCER, "3D/Objects/enforcer.model");
    let blocker = model(BLOCKER, "3D/Objects/blocker.model");
    let mut entries: Vec<(String, Vec<u8>)> = base
        .into_iter()
        .filter(|(name, _)| {
            !name.starts_with("3D/Objects/")
                && !matches!(
                    name.as_str(),
                    "3D/3dmodel.model"
                        | "3D/_rels/3dmodel.model.rels"
                        | "Metadata/model_settings.config"
                )
        })
        .collect();
    for (name, xml) in [
        (
            "3D/Objects/base-box.stl_1.model",
            model(BASE, "3D/Objects/base-box.stl_1.model"),
        ),
        ("3D/Objects/modifier.model", retag(&modifier, 3, 2)),
        ("3D/Objects/negative.model", retag(&negative, 3, 3)),
        ("3D/Objects/enforcer.model", retag(&enforcer, 3, 4)),
        ("3D/Objects/blocker.model", retag(&blocker, 3, 5)),
    ] {
        entries.push((name.to_owned(), painted(&xml).into_bytes()));
    }
    entries.push((
        "3D/_rels/3dmodel.model.rels".to_owned(),
        RELS.as_bytes().to_vec(),
    ));
    entries.push(("3D/3dmodel.model".to_owned(), MODEL.as_bytes().to_vec()));
    entries.push((
        "Metadata/model_settings.config".to_owned(),
        model_settings().into_bytes(),
    ));
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn archive(path: &str) -> Vec<(String, Vec<u8>)> {
    let bytes = fs::read(repo_root().join(path)).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|index| {
            let mut member = archive.by_index(index).unwrap();
            let mut bytes = Vec::new();
            member.read_to_end(&mut bytes).unwrap();
            (member.name().to_owned(), bytes)
        })
        .collect()
}

fn model(path: &str, member: &str) -> String {
    let bytes = fs::read(repo_root().join(path)).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut text = String::new();
    archive
        .by_name(member)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

fn retag(xml: &str, old: u32, new: u32) -> String {
    let needle = format!("<object id=\"{old}\"");
    assert_eq!(xml.matches(&needle).count(), 1);
    xml.replacen(&needle, &format!("<object id=\"{new}\""), 1)
}

fn painted(xml: &str) -> String {
    let start = xml.find("<triangle ").unwrap();
    let end = start + xml[start..].find("/>").unwrap();
    format!(
        "{} paint_supports=\"4\" paint_seam=\"8\" paint_color=\"8\" paint_fuzzy_skin=\"4\"{}",
        &xml[..end],
        &xml[end..]
    )
}

fn model_settings() -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<config>\n  <object id=\"2\">\n    <metadata key=\"name\" value=\"combined-volumes\"/>\n    <metadata key=\"extruder\" value=\"1\"/>\n",
    );
    out.push_str(&part(PartFixture {
        id: 1,
        subtype: "normal_part",
        name: "base-box.stl",
        source: "base-box.stl",
        extra: "",
        seam: None,
        source_volume: 0,
    }));
    out.push_str(&part(PartFixture {
        id: 2,
        subtype: "modifier_part",
        name: "modifier",
        source: "modifier.model",
        extra: PRECISE,
        seam: Some("precise_seam_left"),
        source_volume: 1,
    }));
    out.push_str(&part(PartFixture {
        id: 3,
        subtype: "negative_part",
        name: "negative",
        source: "negative.model",
        extra: CANONICAL,
        seam: None,
        source_volume: 2,
    }));
    out.push_str(&part(PartFixture {
        id: 4,
        subtype: "support_enforcer",
        name: "enforcer",
        source: "enforcer.model",
        extra: "",
        seam: None,
        source_volume: 3,
    }));
    out.push_str(&part(PartFixture {
        id: 5,
        subtype: "support_blocker",
        name: "blocker",
        source: "blocker.model",
        extra: "",
        seam: None,
        source_volume: 4,
    }));
    out.push_str(
        "  </object>\n  <plate>\n    <metadata key=\"plater_id\" value=\"1\"/>\n    <metadata key=\"plater_name\" value=\"\"/>\n    <metadata key=\"locked\" value=\"false\"/>\n    <metadata key=\"filament_map_mode\" value=\"Auto For Flush\"/>\n    <metadata key=\"gcode_file\" value=\"\"/>\n    <model_instance>\n      <metadata key=\"object_id\" value=\"2\"/>\n      <metadata key=\"instance_id\" value=\"0\"/>\n      <metadata key=\"identify_id\" value=\"45\"/>\n    </model_instance>\n  </plate>\n  <assemble>\n  </assemble>\n</config>\n",
    );
    out
}

struct PartFixture<'a> {
    id: u32,
    subtype: &'a str,
    name: &'a str,
    source: &'a str,
    extra: &'a str,
    seam: Option<&'a str>,
    source_volume: u32,
}

fn part(spec: PartFixture<'_>) -> String {
    let PartFixture {
        id,
        subtype,
        name,
        source,
        extra,
        seam,
        source_volume,
    } = spec;
    let mut out = format!("    <part id=\"{id}\" subtype=\"{subtype}\">\n");
    if let Some(seam) = seam {
        out.push_str(&format!(
            "      <metadata key=\"precise_seam_type\" value=\"{seam}\"/>\n"
        ));
    }
    out.push_str(&format!(
        "      <metadata key=\"name\" value=\"{name}\"/>\n      <metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/>\n      <metadata key=\"source_file\" value=\"{source}\"/>\n      <metadata key=\"source_object_id\" value=\"0\"/>\n      <metadata key=\"source_volume_id\" value=\"{source_volume}\"/>\n      <metadata key=\"source_offset_x\" value=\"0\"/>\n      <metadata key=\"source_offset_y\" value=\"0\"/>\n      <metadata key=\"source_offset_z\" value=\"0\"/>\n"
    ));
    out.push_str(extra);
    out.push_str(
        "      <mesh_stat edges_fixed=\"0\" degenerate_facets=\"0\" facets_removed=\"0\" facets_reversed=\"0\" backwards_edges=\"0\"/>\n    </part>\n",
    );
    out
}

const PRECISE: &str = "      <metadata key=\"precise_seam_config:wall_loops\" value=\"03\"/>\n      <metadata key=\"precise_seam_config:bridge_flow\" value=\"1.00\"/>\n      <metadata key=\"precise_seam_config:sparse_infill_density\" value=\"20.0%\"/>\n      <metadata key=\"precise_seam_config:enable_overhang_speed\" value=\"1,0\"/>\n";
const CANONICAL: &str = "      <metadata key=\"wall_loops\" value=\"03\"/>\n      <metadata key=\"bridge_flow\" value=\"1.00\"/>\n      <metadata key=\"sparse_infill_density\" value=\"20.0%\"/>\n      <metadata key=\"infill_wall_overlap\" value=\"15.00%\"/>\n      <metadata key=\"bridge_line_width\" value=\"100.0%\"/>\n      <metadata key=\"print_extruder_id\" value=\"01,002\"/>\n      <metadata key=\"bridge_speed\" value=\"25.0\"/>\n      <metadata key=\"internal_bridge_speed\" value=\"150.0%\"/>\n      <metadata key=\"top_shell_layers\" value=\"04\"/>\n      <metadata key=\"fuzzy_skin_thickness\" value=\"0.20\"/>\n      <metadata key=\"enable_overhang_speed\" value=\"1,0\"/>\n      <metadata key=\"seam_gap\" value=\"10.0%\"/>\n      <metadata key=\"extruder\" value=\"1\"/>\n";

const RELS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\n <Relationship Target=\"/3D/Objects/base-box.stl_1.model\" Id=\"rel-1\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n <Relationship Target=\"/3D/Objects/modifier.model\" Id=\"rel-2\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n <Relationship Target=\"/3D/Objects/negative.model\" Id=\"rel-3\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n <Relationship Target=\"/3D/Objects/enforcer.model\" Id=\"rel-4\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n <Relationship Target=\"/3D/Objects/blocker.model\" Id=\"rel-5\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>\n</Relationships>";

const MODEL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\" xmlns:BambuStudio=\"http://schemas.bambulab.com/package/2021\" xmlns:p=\"http://schemas.microsoft.com/3dmanufacturing/production/2015/06\" requiredextensions=\"p\">\n <metadata name=\"Application\">BambuStudio-02.06.00.51</metadata>\n <metadata name=\"OrcaSlicer\">2.4.2</metadata>\n <metadata name=\"BambuStudio:3mfVersion\">1</metadata>\n <resources>\n  <object id=\"2\" p:UUID=\"00000001-61cb-4c03-9d28-80fed5dfa1dc\" type=\"model\">\n   <components>\n    <component p:path=\"/3D/Objects/base-box.stl_1.model\" objectid=\"1\" p:UUID=\"00010000-b206-40ff-9872-83e8017abed1\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>\n    <component p:path=\"/3D/Objects/modifier.model\" objectid=\"2\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>\n    <component p:path=\"/3D/Objects/negative.model\" objectid=\"3\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>\n    <component p:path=\"/3D/Objects/enforcer.model\" objectid=\"4\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>\n    <component p:path=\"/3D/Objects/blocker.model\" objectid=\"5\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>\n   </components>\n  </object>\n </resources>\n <build p:UUID=\"2c7c17d8-22b5-4d84-8835-1976022ea369\">\n  <item objectid=\"2\" p:UUID=\"00000002-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 110 110 0\" printable=\"1\" auto_drop=\"1\"/>\n </build>\n</model>\n";
