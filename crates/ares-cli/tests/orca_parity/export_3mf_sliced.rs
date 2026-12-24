use std::{fs, path::Path};

use serde_json::{Value, json};

use crate::{OrcaRunner, presets::VendorProfiles, runner::repo_root};

const SETTINGS: [&str; 4] = [
    "--load-settings",
    "machine.json;process.json",
    "--load-filaments",
    "filament.json",
];
const STL: &str = "3mf-export.stl";
const GCODE: &str = "Metadata/plate_1.gcode";
#[path = "export_3mf_sliced/allow_newer.rs"]
mod allow_newer;
#[path = "export_3mf_sliced/assemble_items.rs"]
mod assemble_items;
#[path = "export_3mf_sliced/backup_ids.rs"]
mod backup_ids;
#[path = "export_3mf_sliced/byobject_seeded_ordering.rs"]
mod byobject_seeded_ordering;
#[path = "export_3mf_sliced/comparator.rs"]
pub(crate) mod comparator;
#[path = "export_3mf_sliced/comparison_tests.rs"]
mod comparison_tests;
#[path = "export_3mf_sliced/direct_variants.rs"]
mod direct_variants;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/directory_export_path.rs"]
mod directory_export_path;
#[path = "export_3mf_sliced/filament_sequence.rs"]
mod filament_sequence;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/filename_scale.rs"]
mod filename_scale;
#[path = "export_3mf_sliced/first_extruder.rs"]
mod first_extruder;
#[path = "export_3mf_sliced/host_fields.rs"]
mod host_fields;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/invalid_plate.rs"]
mod invalid_plate;
#[path = "export_3mf_sliced/invoke.rs"]
mod invoke;
#[path = "export_3mf_sliced/plate_maps.rs"]
mod plate_maps;
#[path = "export_3mf_sliced/project_settings_filament_maps.rs"]
mod project_settings_filament_maps;
#[path = "export_3mf_sliced/project_settings_volume_map.rs"]
mod project_settings_volume_map;
#[path = "export_3mf_sliced/resaved.rs"]
mod resaved;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/stl_outputdir.rs"]
mod stl_outputdir;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/stl_plate_selection.rs"]
mod stl_plate_selection;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/stl_slice_one.rs"]
mod stl_slice_one;
pub(crate) use invoke::invoke;
#[path = "export_3mf_sliced/absent_colour.rs"]
mod absent_colour;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/retained_catalog.rs"]
mod retained_catalog;
#[path = "export_3mf_sliced/root_cases.rs"]
mod root_cases;
#[path = "export_3mf_sliced/saved_affine_source_provenance.rs"]
mod saved_affine_source_provenance;
#[path = "export_3mf_sliced/saved_affine_source_translation.rs"]
mod saved_affine_source_translation;
#[path = "export_3mf_sliced/saved_archive_assets.rs"]
mod saved_archive_assets;
#[path = "export_3mf_sliced/saved_auxiliary_source.rs"]
mod saved_auxiliary_source;
#[path = "export_3mf_sliced/saved_bed_placement.rs"]
mod saved_bed_placement;
#[path = "export_3mf_sliced/saved_brim_ear_points.rs"]
mod saved_brim_ear_points;
#[path = "export_3mf_sliced/saved_build_transforms.rs"]
mod saved_build_transforms;
#[path = "export_3mf_sliced/saved_custom_gcodes.rs"]
mod saved_custom_gcodes;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/saved_empty_import_replacements.rs"]
mod saved_empty_import_replacements;
#[path = "export_3mf_sliced/saved_layer_config_ranges.rs"]
mod saved_layer_config_ranges;
#[path = "export_3mf_sliced/saved_layer_height_profile.rs"]
mod saved_layer_height_profile;
#[path = "export_3mf_sliced/saved_loaded_config.rs"]
mod saved_loaded_config;
#[path = "export_3mf_sliced/saved_mesh_stat.rs"]
mod saved_mesh_stat;
#[path = "export_3mf_sliced/saved_modifier_volume.rs"]
mod saved_modifier_volume;
#[path = "export_3mf_sliced/saved_multi_instance.rs"]
mod saved_multi_instance;
#[path = "export_3mf_sliced/saved_negative_volume.rs"]
mod saved_negative_volume;
#[path = "export_3mf_sliced/saved_painted_color_seam.rs"]
mod saved_painted_color_seam;
#[path = "export_3mf_sliced/saved_painted_supports.rs"]
mod saved_painted_supports;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/saved_part_extruder.rs"]
mod saved_part_extruder;
#[path = "export_3mf_sliced/saved_part_provenance.rs"]
mod saved_part_provenance;
#[path = "export_3mf_sliced/saved_plate_bbox.rs"]
mod saved_plate_bbox;
#[path = "export_3mf_sliced/saved_plate_bbox_efc.rs"]
mod saved_plate_bbox_efc;
#[path = "export_3mf_sliced/saved_plate_membership.rs"]
mod saved_plate_membership;
#[path = "export_3mf_sliced/saved_plate_options.rs"]
mod saved_plate_options;
#[path = "export_3mf_sliced/saved_plate_previews.rs"]
mod saved_plate_previews;
#[path = "export_3mf_sliced/saved_precise_seam.rs"]
mod saved_precise_seam;
#[path = "export_3mf_sliced/saved_sequential_clearance.rs"]
mod saved_sequential_clearance;
#[path = "export_3mf_sliced/saved_shared_split_meshes.rs"]
mod saved_shared_split_meshes;
#[path = "export_3mf_sliced/saved_single_extruder_map.rs"]
mod saved_single_extruder_map;
mod saved_slice_zero;
#[path = "export_3mf_sliced/saved_sliced_arrange.rs"]
mod saved_sliced_arrange;
#[path = "export_3mf_sliced/saved_small_preview.rs"]
mod saved_small_preview;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/saved_stops.rs"]
mod saved_stops;
#[path = "export_3mf_sliced/saved_support_blocker.rs"]
mod saved_support_blocker;
#[path = "export_3mf_sliced/saved_support_enforcer.rs"]
mod saved_support_enforcer;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/saved_uptodate_print_options.rs"]
mod saved_uptodate_print_options;
#[path = "export_3mf_sliced/slice_info_mixed_filaments.rs"]
mod slice_info_mixed_filaments;
#[path = "export_3mf_sliced/slice_info_physical_assignments.rs"]
mod slice_info_physical_assignments;
#[path = "export_3mf_sliced/slice_info_traditional_timelapse.rs"]
mod slice_info_traditional_timelapse;
#[path = "export_3mf_sliced/slice_info_used_nozzles.rs"]
mod slice_info_used_nozzles;
#[path = "export_3mf_sliced/slice_info_vectors.rs"]
mod slice_info_vectors;
#[path = "export_3mf_sliced/slice_info_vitrification.rs"]
mod slice_info_vitrification;
#[path = "export_3mf_sliced/tower_bbox.rs"]
mod tower_bbox;
#[path = "export_3mf_sliced/tray_info_idx.rs"]
mod tray_info_idx;
#[path = "export_3mf_sliced/two_slot_archive.rs"]
mod two_slot_archive;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/uptodate.rs"]
mod uptodate;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/write_failure.rs"]
mod write_failure;

#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/replacement.rs"]
mod replacement;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/saved_outputdir_replacements.rs"]
mod saved_outputdir_replacements;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/saved_routes.rs"]
mod saved_routes;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/saved_routes_bool_nullable_vector.rs"]
mod saved_routes_bool_nullable_vector;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/saved_routes_enum_nullable_vector.rs"]
mod saved_routes_enum_nullable_vector;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/saved_routes_enum_vector.rs"]
mod saved_routes_enum_vector;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/saved_routes_points_groups_vector.rs"]
mod saved_routes_points_groups_vector;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/saved_routes_points_vector.rs"]
mod saved_routes_points_vector;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/saved_routes_scalar_float_or_percent.rs"]
mod saved_routes_scalar_float_or_percent;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/saved_routes_scalar_percent.rs"]
mod saved_routes_scalar_percent;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/saved_routes_scalar_point.rs"]
mod saved_routes_scalar_point;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/saved_routes_scalar_string.rs"]
mod saved_routes_scalar_string;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/saved_routes_strings_vector.rs"]
mod saved_routes_strings_vector;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/saved_triangle_limit.rs"]
mod saved_triangle_limit;
#[cfg(target_os = "linux")]
#[path = "export_3mf_sliced/selection.rs"]
mod selection;
#[path = "export_3mf_sliced/selection_stored_members.rs"]
mod selection_stored_members;

use comparator::{compare_members, read_members};

pub(super) fn compare_sliced_archives(native: &Path, ares: &Path) {
    compare_members(read_members(native), read_members(ares));
}
enum SlicedInput {
    Stl,
    ChamferedStl,
    Saved(SavedShape),
    MinSave(SavedShape),
}

#[derive(Clone, Copy)]
enum SavedShape {
    Single,
    TwoObjects,
    TwoObjectsWithParts,
}
fn sliced_archive_matches_native(input: SlicedInput) {
    let saved = matches!(input, SlicedInput::Saved(_) | SlicedInput::MinSave(_));
    let min_save = matches!(input, SlicedInput::MinSave(_));
    let chamfered = matches!(input, SlicedInput::ChamferedStl);
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    for dir in [&native_cwd, &ares_cwd] {
        fs::create_dir_all(dir.join("out")).unwrap();
    }
    if let SlicedInput::Saved(shape) | SlicedInput::MinSave(shape) = input {
        let source = root.join("source/cwd");
        fs::create_dir_all(source.join("out")).unwrap();
        write_saved_input(&runner, &source);
        let mut input = fs::read(source.join("saved.3mf")).unwrap();
        if !matches!(shape, SavedShape::Single) {
            input = super::export_3mf_sliced_rejection::multiobject_project(
                &input,
                matches!(shape, SavedShape::TwoObjectsWithParts),
            );
        }
        for dir in [&native_cwd, &ares_cwd] {
            fs::write(dir.join("saved.3mf"), &input).unwrap();
        }
    } else {
        write_inputs(&native_cwd);
        if chamfered {
            fs::write(native_cwd.join(STL), chamfered_stl()).unwrap();
        }
        for file in [STL, "machine.json", "process.json", "filament.json"] {
            fs::copy(native_cwd.join(file), ares_cwd.join(file)).unwrap();
        }
    }
    let mut argv = Vec::new();
    if !saved {
        argv.extend(SETTINGS);
    }
    if min_save {
        argv.push("--min-save");
    }
    argv.extend([
        "--slice",
        "1",
        "--export-3mf",
        "export.3mf",
        if saved { "saved.3mf" } else { STL },
    ]);
    assert_eq!(invoke(runner.bin(), &native_cwd, &argv), Some(0));
    let native = read_members(&native_cwd.join("export.3mf"));
    let split_files = 1 + usize::from(matches!(
        input,
        SlicedInput::Saved(SavedShape::TwoObjects | SavedShape::TwoObjectsWithParts)
    ));
    // SkipModel drops the object files and their relationships (bbs_3mf.cpp:7404,7465).
    assert_eq!(native.len(), if min_save { 11 } else { 12 + split_files });
    let ares = Path::new(env!("CARGO_BIN_EXE_ares"));
    assert_eq!(
        invoke(ares, &ares_cwd, &argv),
        Some(0),
        "slice and export failed in {}",
        ares_cwd.display()
    );
    let actual = read_members(&ares_cwd.join("export.3mf"));
    let gcode = &actual
        .iter()
        .find(|entry| entry.name == GCODE)
        .unwrap()
        .bytes;
    assert_eq!(
        std::str::from_utf8(gcode)
            .unwrap()
            .split('\n')
            .filter(|line| line.starts_with("; generated by "))
            .collect::<Vec<_>>(),
        [concat!(
            "; generated by OrcaSlicer Ares-",
            env!("CARGO_PKG_VERSION"),
            " on 1980-01-01 at 00:00:00"
        )]
    );
    let plate_json = |members: &[comparator::Member]| {
        members
            .iter()
            .position(|member| member.name == "Metadata/plate_1.json")
            .unwrap()
    };
    assert!(
        native[plate_json(&native)].bytes == actual[plate_json(&actual)].bytes,
        "plate JSON bytes differ in {}",
        root.display()
    );
    compare_members(native, actual);
    for cwd in [&native_cwd, &ares_cwd] {
        assert!(!cwd.join("plate_1.gcode").exists());
        assert_eq!(fs::read_dir(cwd.join("out")).unwrap().count(), 0);
    }
}

fn chamfered_stl() -> Vec<u8> {
    // A chamfer with binary-exact endpoints gives a fractional first-layer area
    // while keeping the mesh bounds and the center of its bounds integral.
    let outline = [
        [0.0_f32, 0.0_f32],
        [26.0, 0.0],
        [26.0, 26.0 - 635.0 / 128.0],
        [26.0 - 301.0 / 64.0, 26.0],
        [0.0, 26.0],
    ];
    let faces = (1..outline.len() - 1)
        .flat_map(|i| [[0, i + 1, i], [5, 5 + i, 6 + i]])
        .chain((0..outline.len()).flat_map(|i| {
            let next = (i + 1) % outline.len();
            [[i, next, next + 5], [i, next + 5, i + 5]]
        }))
        .collect::<Vec<_>>();
    let mut bytes = vec![0; 80];
    bytes.extend((faces.len() as u32).to_le_bytes());
    for face in faces {
        bytes.extend([0; 12]);
        for vertex in face {
            let [x, y] = outline[vertex % outline.len()];
            let z: f32 = if vertex < outline.len() { 0.0 } else { 2.0 };
            for coordinate in [x, y, z] {
                bytes.extend(coordinate.to_le_bytes());
            }
        }
        bytes.extend([0; 2]);
    }
    bytes
}

pub(super) fn write_saved_input(runner: &OrcaRunner, dir: &Path) {
    write_inputs(dir);
    let argv = [SETTINGS.as_slice(), &["--export-3mf", "saved.3mf", STL]].concat();
    assert_eq!(invoke(runner.bin(), dir, &argv), Some(0));
}

fn write_inputs(dir: &Path) {
    let printer = "Bambu Lab X1 Carbon 0.4 nozzle";
    let profiles =
        VendorProfiles::load(&repo_root().join("OrcaSlicer/resources/profiles"), "BBL").unwrap();
    let process = profiles.compatible_process(printer).unwrap();
    let filament = profiles.compatible_filament(printer).unwrap();
    for (kind, mut fields) in [
        ("machine", profiles.machine(printer).unwrap()),
        ("process", profiles.process(&process).unwrap()),
        ("filament", profiles.filament(&filament).unwrap()),
    ] {
        fields.extend([
            ("type".into(), json!(kind)),
            ("from".into(), json!("system")),
            ("instantiation".into(), json!("true")),
        ]);
        fs::write(
            dir.join(format!("{kind}.json")),
            serde_json::to_vec(&Value::Object(fields)).unwrap(),
        )
        .unwrap();
    }
    fs::copy(repo_root().join("tests/parity/cube10.stl"), dir.join(STL)).unwrap();
}
