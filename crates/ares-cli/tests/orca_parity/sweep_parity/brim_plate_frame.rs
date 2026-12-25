//! Brim.cpp:69-85,669-705,905-912,990-1000: brim geometry runs in plate-local
//! coordinates (`shift_without_plate_offset`) before final plate-origin shift.

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use super::{normal_gcode, temp_root};
use crate::{
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

fn extra_model_objects() -> &'static str {
    concat!(
        "  <object id=\"4\" p:UUID=\"00000004-61cb-4c03-9d28-80fed5dfa1dc\" type=\"model\">\n",
        "   <components>\n",
        "    <component p:path=\"/3D/Objects/cube10.stl_1.model\" objectid=\"1\" p:UUID=\"00010000-b206-40ff-9872-83e8017abed1\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>\n",
        "   </components>\n",
        "  </object>\n",
        "  <object id=\"5\" p:UUID=\"00000005-61cb-4c03-9d28-80fed5dfa1dc\" type=\"model\">\n",
        "   <components>\n",
        "    <component p:path=\"/3D/Objects/cube10.stl_1.model\" objectid=\"1\" p:UUID=\"00010000-b206-40ff-9872-83e8017abed1\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/>\n",
        "   </components>\n",
        "  </object>\n",
        " </resources>"
    )
}

fn extra_build_items() -> &'static str {
    concat!(
        "  <item objectid=\"4\" p:UUID=\"00000004-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 110 -154 5\" printable=\"1\" auto_drop=\"1\"/>\n",
        "  <item objectid=\"5\" p:UUID=\"00000005-b1ec-4553-aec9-835e5b724bb4\" transform=\"1 0 0 0 1 0 0 0 1 374 -154 5\" printable=\"1\" auto_drop=\"1\"/>\n",
        " </build>"
    )
}

fn extra_config_object(id: &str, brim: Option<&str>) -> String {
    let brim_meta = match brim {
        Some(kind) => format!(
            "    <metadata key=\"brim_type\" value=\"{kind}\"/>\n    \
             <metadata key=\"brim_width\" value=\"5\"/>\n"
        ),
        None => String::new(),
    };
    format!(
        "  <object id=\"{id}\">\n    \
         <metadata key=\"name\" value=\"cube10.stl\"/>\n    \
         <metadata key=\"extruder\" value=\"1\"/>\n\
         {brim_meta}\
             <part id=\"1\" subtype=\"normal_part\">\n      \
               <metadata key=\"name\" value=\"cube10.stl\"/>\n      \
               <metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/>\n      \
               <metadata key=\"source_file\" value=\"cube10.stl\"/>\n      \
               <metadata key=\"source_object_id\" value=\"0\"/>\n      \
               <metadata key=\"source_volume_id\" value=\"0\"/>\n      \
               <metadata key=\"source_offset_x\" value=\"0\"/>\n      \
               <metadata key=\"source_offset_y\" value=\"0\"/>\n      \
               <metadata key=\"source_offset_z\" value=\"0\"/>\n      \
               <mesh_stat edges_fixed=\"0\" degenerate_facets=\"0\" facets_removed=\"0\" facets_reversed=\"0\" backwards_edges=\"0\"/>\n    \
             </part>\n  \
         </object>\n"
    )
}

fn extra_plate(plate_id: &str, object_id: &str, identify_id: &str) -> String {
    format!(
        "  <plate>\n    \
         <metadata key=\"plater_id\" value=\"{plate_id}\"/>\n    \
         <metadata key=\"plater_name\" value=\"\"/>\n    \
         <metadata key=\"locked\" value=\"false\"/>\n    \
         <metadata key=\"filament_map_mode\" value=\"Auto For Flush\"/>\n    \
         <metadata key=\"gcode_file\" value=\"\"/>\n    \
         <model_instance>\n      \
           <metadata key=\"object_id\" value=\"{object_id}\"/>\n      \
           <metadata key=\"instance_id\" value=\"0\"/>\n      \
           <metadata key=\"identify_id\" value=\"{identify_id}\"/>\n    \
         </model_instance>\n  \
         </plate>\n"
    )
}

fn patch_entry(
    name: &str,
    data: Vec<u8>,
    brims: (Option<&str>, Option<&str>, Option<&str>),
) -> Vec<u8> {
    if name == "3D/3dmodel.model" {
        let xml = String::from_utf8(data).unwrap();
        let xml = xml.replacen(" </resources>", extra_model_objects(), 1);
        return xml
            .replacen(" </build>", extra_build_items(), 1)
            .into_bytes();
    }
    if name == "Metadata/model_settings.config" {
        let mut xml = String::from_utf8(data).unwrap();
        if let Some(kind) = brims.0 {
            let injected = format!(
                "<object id=\"2\">\n    \
                 <metadata key=\"brim_type\" value=\"{kind}\"/>\n    \
                 <metadata key=\"brim_width\" value=\"5\"/>"
            );
            xml = xml.replacen("<object id=\"2\">", &injected, 1);
        }
        let objects = format!(
            "{}{}  <plate>",
            extra_config_object("4", brims.1),
            extra_config_object("5", brims.2)
        );
        xml = xml.replacen("  <plate>", &objects, 1);
        let plates = format!(
            "{}{}  <assemble>",
            extra_plate("3", "4", "92"),
            extra_plate("4", "5", "93")
        );
        return xml.replacen("  <assemble>", &plates, 1).into_bytes();
    }
    data
}

fn patch_four_plates(base: &[u8], brims: (Option<&str>, Option<&str>, Option<&str>)) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            let data = patch_entry(&name, data, brims);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn compare_all_plates(runner: &OrcaRunner, root: &Path, argv: &[OsString]) {
    let native = run(runner.bin(), root, "native", argv);
    let native_cwd = root.join("native/cwd");
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native failed at {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout differs at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs at {root:?}");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "complete report differs at {root:?}"
    );
    for plate in 1..=4 {
        let rel = format!("out/plate_{plate}.gcode");
        assert_eq!(
            normal_gcode(&ares_cwd.join(&rel)),
            normal_gcode(&native_cwd.join(&rel)),
            "complete G-code differs for {rel} at {root:?}"
        );
    }
}

fn check_case(label: &str, brims: (Option<&str>, Option<&str>, Option<&str>)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("brim-plate-frame-{label}-"));
    let base =
        fs::read(repo_root().join("tests/parity/custom-gcode-overview/two-plates.3mf")).unwrap();
    let project = patch_four_plates(&base, brims);
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    compare_all_plates(&runner, &root, &argv);
}

#[test]
fn brim_plate_frame_four_plates_outer_brim_matches_native() {
    check_case("outer-plate3", (None, Some("outer_only"), None));
}

#[test]
fn brim_plate_frame_four_plates_brim_ears_matches_native() {
    check_case(
        "ears-plate3-4",
        (None, Some("brim_ears"), Some("brim_ears")),
    );
}

#[test]
fn brim_plate_frame_plate1_origin_zero_control_matches_native() {
    check_case("plate1-control", (Some("outer_only"), None, None));
}
