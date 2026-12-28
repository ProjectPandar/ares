//! Witnesses for the v2.5.5 wall, slice, shared-layer, and region fixes.
#[path = "orca_255_walls/support.rs"]
mod support;

use serde_json::json;
use support::mesh::{NOTCHED_STRIP, append_mesh, box_mesh, grid_prism, prism};
use support::{
    compare_normalized, custom_mesh_project, edit_config, find_from, normalized_executable,
    replace_entry, rewrite_entries, slice_ares, slice_ares_api, slice_native,
};

const ACTIVE_SPIRAL: &[u8] =
    include_bytes!("../../../../../tests/parity/spiral-layer-ranges/active.3mf");
const TRANSFORM_RANGES: &[u8] =
    include_bytes!("../../../../../tests/parity/object-layer-profiles/transform-group-ranges.3mf");
const X1C_ARACHNE: &[u8] = include_bytes!(
    "../../../../../tests/parity/wall-generator-arachne/x1c-wall-generator-arachne.3mf"
);
const XY_COPY: &[u8] =
    include_bytes!("../../../../../tests/parity/print-object-centering/xy-copy.3mf");
const PAINTED_SPIRAL: &[u8] =
    include_bytes!("../../../../../tests/parity/saved-painted/pdiffer.3mf");
const PAINTED_FUZZY: &[u8] =
    include_bytes!("../../../../../tests/parity/painted-fuzzy/stock-fuzzy-painted-face.3mf");
const FUZZY_CONTOUR: &[u8] = include_bytes!(
    "../../../../../tests/parity/painted-fuzzy/stock-fuzzy-painted-xy-contour-compensation.3mf"
);
const FUZZY_HOLE: &[u8] = include_bytes!(
    "../../../../../tests/parity/painted-fuzzy/stock-fuzzy-painted-holed-xy-hole-compensation.3mf"
);
const BRIDGE_FLOW: &[u8] =
    include_bytes!("../../../../../tests/parity/bridge-flow-admission/flow-1-1.3mf");
const SINGLE: &[u8] =
    include_bytes!("../../../../../tests/parity/print-object-centering/single.3mf");

fn spiral_project(range_xml: &[u8], update: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let project = replace_entry(ACTIVE_SPIRAL, "Metadata/layer_config_ranges.xml", range_xml);
    edit_config(&project, update)
}

#[test]
fn orca_255_spiral_height_range_uses_object_filaments() {
    let project = replace_entry(
        ACTIVE_SPIRAL,
        "Metadata/layer_config_ranges.xml",
        b"<?xml version=\"1.0\" encoding=\"utf-8\"?><objects><object id=\"1\"><range min_z=\"2\" max_z=\"6\"><option opt_key=\"layer_height\">0.2</option><option opt_key=\"wall_loops\">2</option></range></object></objects>",
    );
    compare_normalized(&project, "orca255-spiral-height-range-material-");
}

#[test]
fn orca_255_spiral_height_range_slicing_mode() {
    compare_normalized(ACTIVE_SPIRAL, "orca255-spiral-height-range-mode-");
}

#[test]
fn orca_255_height_range_follows_z_shrinkage() {
    let project = spiral_project(
        b"<?xml version=\"1.0\" encoding=\"utf-8\"?><objects><object id=\"1\"><range min_z=\"2\" max_z=\"6\"><option opt_key=\"layer_height\">0.1</option><option opt_key=\"sparse_infill_density\">50%</option></range></object></objects>",
        |config| {
            config["spiral_mode"] = json!("0");
            config["filament_shrinkage_compensation_z"] = json!(["95%"]);
            config["sparse_infill_density"] = json!("20%");
        },
    );
    compare_normalized(&project, "orca255-height-range-z-shrinkage-");
}

#[test]
fn orca_255_shared_slices_check_height_ranges() {
    let project = rewrite_entries(TRANSFORM_RANGES, |name, bytes| {
        if name != "3D/3dmodel.model" {
            return;
        }
        let xml = String::from_utf8(std::mem::take(bytes)).unwrap();
        *bytes = xml
            .replace(
                "transform=\"0 1 0 -1 0 0 0 0 1 130 110 0\"",
                "transform=\"1 0 0 0 1 0 0 0 1 130 110 0\"",
            )
            .into_bytes();
    });
    compare_normalized(&project, "orca255-shared-height-ranges-");
}

fn center_offset_project() -> Vec<u8> {
    let mesh = prism(&[(0.0, 0.0), (30.0, 0.0), (0.0, 10.0)], (0.0, 10.0));
    let project = custom_mesh_project(X1C_ARACHNE, mesh, |config| {
        config["wall_generator"] = json!("classic");
        config["layer_height"] = json!("0.2");
        config["initial_layer_print_height"] = json!("0.2");
        config["enable_prime_tower"] = json!("0");
        config["enable_support"] = json!("0");
        config["skirt_loops"] = json!("0");
    });
    let project = rewrite_entries(&project, |name, bytes| {
        if name != "3D/3dmodel.model" {
            return;
        }
        let xml = String::from_utf8(std::mem::take(bytes)).unwrap();
        let prefix = &xml[..xml.find("<resources>").unwrap()];
        let body = format!(
            "{prefix}<resources>\
             <object id=\"2\" p:UUID=\"00000001-61cb-4c03-9d28-80fed5dfa1dc\" type=\"model\"><components><component p:path=\"/3D/Objects/ksr_fdmtest_v4.drc_2.model\" objectid=\"1\" p:UUID=\"00010000-b206-40ff-9872-83e8017abed1\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/></components></object>\
             <object id=\"3\" p:UUID=\"00000003-61cb-4c03-9d28-80fed5dfa1dc\" type=\"model\"><components><component p:path=\"/3D/Objects/ksr_fdmtest_v4.drc_2.model\" objectid=\"1\" p:UUID=\"00010000-b206-40ff-9872-83e8017abed1\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/></components></object>\
             </resources>\
             <build p:UUID=\"2c7c17d8-22b5-4d84-8835-1976022ea369\">\
             <item objectid=\"2\" transform=\"1 0 0 0 1 0 0 0 1 100 100 0\" printable=\"1\" auto_drop=\"1\"/>\
             <item objectid=\"3\" transform=\"0.5 0.8660254037844386 0 -0.8660254037844386 0.5 0 0 0 1 150 100 0\" printable=\"1\" auto_drop=\"1\"/>\
             <item objectid=\"3\" transform=\"1 0 0 0 1 0 0 0 1 200 100 0\" printable=\"1\" auto_drop=\"1\"/>\
             </build></model>"
        );
        *bytes = body.into_bytes();
    });
    rewrite_entries(&project, |name, bytes| {
        if name != "Metadata/model_settings.config" {
            return;
        }
        let object = |id: u32| {
            format!(
                "  <object id=\"{id}\"><metadata key=\"name\" value=\"ksr_fdmtest_v4.drc\"/><metadata key=\"extruder\" value=\"1\"/><part id=\"1\" subtype=\"normal_part\"><metadata key=\"name\" value=\"ksr_fdmtest_v4.drc\"/><metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/><metadata key=\"source_file\" value=\"ksr_fdmtest_v4.drc\"/><metadata key=\"source_object_id\" value=\"0\"/><metadata key=\"source_volume_id\" value=\"0\"/><metadata key=\"source_offset_x\" value=\"0\"/><metadata key=\"source_offset_y\" value=\"0\"/><metadata key=\"source_offset_z\" value=\"0\"/><mesh_stat edges_fixed=\"0\" degenerate_facets=\"0\" facets_removed=\"0\" facets_reversed=\"0\" backwards_edges=\"0\"/></part></object>"
            )
        };
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><config>{}{}<plate><metadata key=\"plater_id\" value=\"1\"/><model_instance><metadata key=\"object_id\" value=\"2\"/><metadata key=\"instance_id\" value=\"0\"/><metadata key=\"identify_id\" value=\"14\"/></model_instance><model_instance><metadata key=\"object_id\" value=\"3\"/><metadata key=\"instance_id\" value=\"0\"/><metadata key=\"identify_id\" value=\"15\"/></model_instance><model_instance><metadata key=\"object_id\" value=\"3\"/><metadata key=\"instance_id\" value=\"1\"/><metadata key=\"identify_id\" value=\"16\"/></model_instance></plate><assemble/></config>",
            object(2),
            object(3)
        );
        *bytes = body.into_bytes();
    })
}

#[test]
fn orca_255_shared_slices_check_center_offsets() {
    compare_normalized(&center_offset_project(), "orca255-shared-center-offset-");
}

#[test]
fn orca_255_single_top_wall_clips_walls_over_top() {
    for wall_generator in ["classic", "arachne"] {
        let mut mesh = box_mesh(0.0, 0.0, 40.0, 40.0, 0.0, 5.0);
        for (x, y) in [(0.0, 0.0), (30.0, 0.0), (0.0, 30.0), (30.0, 30.0)] {
            append_mesh(&mut mesh, box_mesh(x, y, x + 10.0, y + 10.0, 0.0, 10.0));
        }
        let project = custom_mesh_project(X1C_ARACHNE, mesh, |config| {
            config["wall_generator"] = json!(wall_generator);
            config["only_one_wall_top"] = json!("1");
            config["top_surface_expansion"] = json!("2");
            config["wall_loops"] = json!("3");
            config["layer_height"] = json!("0.2");
            config["initial_layer_print_height"] = json!("0.2");
            config["enable_prime_tower"] = json!("0");
            config["enable_support"] = json!("0");
            config["skirt_loops"] = json!("0");
        });
        compare_normalized(&project, &format!("orca255-top-wall-{wall_generator}-"));
    }
}

#[test]
fn orca_255_arachne_outline_simplify_keeps_far_intersections_out() {
    let project = custom_mesh_project(X1C_ARACHNE, prism(NOTCHED_STRIP, (0.0, 1.0)), |config| {
        config["wall_generator"] = json!("arachne");
        config["layer_height"] = json!("0.2");
        config["initial_layer_print_height"] = json!("0.2");
        config["enable_prime_tower"] = json!("0");
        config["enable_support"] = json!("0");
        config["skirt_loops"] = json!("0");
    });
    compare_normalized(&project, "orca255-arachne-far-intersection-");
}

#[test]
fn orca_255_arachne_does_not_reverse_even_wall_lines() {
    let mut xs: Vec<f32> = vec![0.0, 19.55];
    let mut ys: Vec<f32> = vec![0.0, 19.55];
    for &(x, y) in &[
        (10.2, 10.65),
        (10.15, 17.65),
        (17.75, 17.75),
        (17.7, 10.65),
        (1.85, 10.15),
        (1.8, 17.7),
        (9.4, 17.7),
        (9.45, 10.15),
        (10.15, 1.85),
        (10.1, 8.85),
        (17.75, 8.85),
        (17.7, 1.8),
    ] {
        xs.push(x);
        ys.push(y);
    }
    xs.sort_by(f32::total_cmp);
    xs.dedup();
    ys.sort_by(f32::total_cmp);
    ys.dedup();
    let project = custom_mesh_project(
        X1C_ARACHNE,
        grid_prism(&xs, &ys, |x, y| {
            let holes = [
                (10.15, 17.75, 10.65, 17.75),
                (1.8, 9.45, 10.15, 17.7),
                (10.1, 17.75, 1.8, 8.85),
            ];
            x > 0.0
                && x < 19.55
                && y > 0.0
                && y < 19.55
                && !holes
                    .iter()
                    .any(|&(x0, x1, y0, y1)| x > x0 && x < x1 && y > y0 && y < y1)
        }),
        |config| {
            config["wall_generator"] = json!("arachne");
            config["outer_wall_line_width"] = json!("0.42");
            config["inner_wall_line_width"] = json!("0.45");
            config["wall_loops"] = json!("2");
            config["top_shell_layers"] = json!("0");
            config["bottom_shell_layers"] = json!("0");
            config["sparse_infill_density"] = json!("100%");
            config["layer_height"] = json!("0.2");
            config["initial_layer_print_height"] = json!("0.2");
            config["enable_prime_tower"] = json!("0");
            config["enable_support"] = json!("0");
            config["skirt_loops"] = json!("0");
        },
    );
    compare_normalized(&project, "orca255-arachne-even-wall-direction-");
}

fn width_project(pattern: &str, bridge_width: Option<&str>) -> Vec<u8> {
    edit_config(SINGLE, |config| {
        config["nozzle_diameter"] = json!(["0.2"]);
        config["layer_height"] = json!("0.2");
        config["initial_layer_print_height"] = json!("0.2");
        config["skin_infill_line_width"] = json!("100%");
        config["skeleton_infill_line_width"] = json!("100%");
        config["thick_bridges"] = if bridge_width.is_some() {
            json!("0")
        } else {
            json!("1")
        };
        config["thick_internal_bridges"] = json!("1");
        config["sparse_infill_pattern"] = json!(pattern);
        config["enable_prime_tower"] = json!("0");
        config["enable_support"] = json!("0");
        config["skirt_loops"] = json!("0");
        if let Some(width) = bridge_width {
            config["bridge_line_width"] = json!(width);
        }
    })
}

#[test]
fn orca_255_locked_zag_skin_widths_only_apply_to_locked_zag() {
    let accepted = width_project("grid", None);
    compare_normalized(&accepted, "orca255-skin-width-non-locked-zag-");
    let rejected = width_project("lockedzag", None);
    let error = slice_ares_api(&rejected).unwrap_err();
    assert!(
        matches!(error, ares_core::SliceError::Validate { ref message, .. } if message == "Line width too small"),
        "{error:?}"
    );
}

#[test]
fn orca_255_bridge_width_equal_to_layer_height_is_accepted() {
    let project = edit_config(BRIDGE_FLOW, |config| {
        config["nozzle_diameter"] = json!(["0.2"]);
        config["layer_height"] = json!("0.2");
        config["initial_layer_print_height"] = json!("0.2");
        config["thick_bridges"] = json!("0");
        config["thick_internal_bridges"] = json!("0");
        config["bridge_line_width"] = json!("100%");
        config["enable_prime_tower"] = json!("0");
        config["enable_support"] = json!("0");
        config["skirt_loops"] = json!("0");
    });
    let reference = slice_native(&project, "orca255-bridge-width-equal-layer-");
    assert!(!reference.is_empty());
    let actual = slice_ares(&project).unwrap();
    let expected = normalized_executable(&reference);
    let actual = normalized_executable(&actual);
    assert_eq!(
        actual.len(),
        expected.len(),
        "normalized body length after accepting equal bridge width"
    );
}

#[test]
fn orca_255_rounded_flow_cross_section_uses_diameter() {
    let project = edit_config(BRIDGE_FLOW, |config| {
        config["bridge_flow"] = json!("0.25");
        config["internal_bridge_flow"] = json!("0.25");
        config["thick_bridges"] = json!("0");
    });
    compare_normalized(&project, "orca255-rounded-cross-section-");
}

fn single_painted_tetra() -> Vec<u8> {
    let project = rewrite_entries(PAINTED_SPIRAL, |name, bytes| {
        if name != "3D/3dmodel.model" {
            return;
        }
        let xml = String::from_utf8(std::mem::take(bytes)).unwrap();
        let start = xml.find("  <object id=\"4\"").unwrap();
        let end = find_from(&xml, "</object>", start) + "</object>".len();
        let mut updated = xml[..start].to_owned() + &xml[end..];
        let item_start = updated.find("  <item objectid=\"4\"").unwrap();
        let item_end = find_from(&updated, "\n", item_start) + 1;
        updated.replace_range(item_start..item_end, "");
        *bytes = updated.into_bytes();
    });
    rewrite_entries(&project, |name, bytes| {
        if name != "Metadata/model_settings.config" {
            return;
        }
        let xml = String::from_utf8(std::mem::take(bytes)).unwrap();
        let start = xml.find("  <object id=\"4\"").unwrap();
        let end = find_from(&xml, "</object>", start) + "</object>".len();
        let mut updated = xml[..start].to_owned() + &xml[end..];
        let inst_start = updated
            .find("<model_instance>\n      <metadata key=\"object_id\" value=\"4\"/>")
            .unwrap();
        let inst_end =
            find_from(&updated, "</model_instance>", inst_start) + "</model_instance>".len();
        updated.replace_range(inst_start..inst_end, "");
        *bytes = updated.into_bytes();
    })
}

#[test]
fn orca_255_painted_everywhere_allows_spiral_vase() {
    let project = single_painted_tetra();
    let project = edit_config(&project, |config| {
        config["spiral_mode"] = json!("1");
        config["sparse_infill_density"] = json!("0%");
        config["enable_prime_tower"] = json!("0");
    });
    compare_normalized(&project, "orca255-painted-everywhere-spiral-");
}

#[test]
fn orca_255_painted_everywhere_uses_painted_filament_shrinkage() {
    let project = single_painted_tetra();
    let project = edit_config(&project, |config| {
        config["filament_shrinkage_compensation_z"] = json!(["100%", "95%"]);
        config["filament_shrink"] = json!(["100%", "95%"]);
        config["enable_prime_tower"] = json!("0");
    });
    compare_normalized(&project, "orca255-painted-everywhere-shrinkage-");
}

#[test]
fn orca_255_first_layer_bbox_includes_all_instances() {
    let project = edit_config(XY_COPY, |config| {
        let start = config["machine_start_gcode"].as_str().unwrap().to_owned();
        config["machine_start_gcode"] = json!(format!(
            "{start}\n; first_layer_center=[first_layer_center_no_wipe_tower]"
        ));
        config["enable_prime_tower"] = json!("0");
        config["enable_support"] = json!("0");
        config["skirt_loops"] = json!("0");
    });
    compare_normalized(&project, "orca255-first-layer-bbox-instances-");
}

#[test]
fn orca_255_fuzzy_painting_drops_xy_compensation_only_when_applied() {
    for (project, key) in [
        (FUZZY_CONTOUR, "xy_contour_compensation"),
        (FUZZY_HOLE, "xy_hole_compensation"),
    ] {
        let control = edit_config(project, |config| config[key] = json!("0"));
        let native = normalized_executable(&slice_native(project, "orca255-fuzzy-comp-"));
        let native_control =
            normalized_executable(&slice_native(&control, "orca255-fuzzy-comp-control-"));
        assert_eq!(
            native, native_control,
            "Native drops {key} with fuzzy painting"
        );
        let ares = normalized_executable(&slice_ares(project).unwrap());
        let ares_control = normalized_executable(&slice_ares(&control).unwrap());
        assert_eq!(ares, ares_control, "Ares drops {key} with fuzzy painting");
    }
}

#[test]
fn orca_255_out_of_range_fuzzy_parameters_keep_painted_fuzzy_off() {
    let project = edit_config(PAINTED_FUZZY, |config| {
        config["fuzzy_skin"] = json!("all");
        config["fuzzy_skin_thickness"] = json!("0.0005");
        config["enable_prime_tower"] = json!("0");
        config["enable_support"] = json!("0");
        config["skirt_loops"] = json!("0");
    });
    compare_normalized(&project, "orca255-fuzzy-out-of-range-");
}
