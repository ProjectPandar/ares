//! `Support/TreeSupport3D.cpp:3488-3522,3670`, `Support/TreeModelVolumes.cpp:76,197-209`,
//! `Support/SupportCommon.cpp:104-183`, and `Print.cpp:3581,3716`:
//! 3D bed exclusion volumes on organic tree supports.
#![cfg(target_os = "linux")]

#[path = "organic_tree_exclusion_volumes/fixture.rs"]
mod fixture;

use serde_json::json;

use fixture::{ExclusionCase, H2D, TOOLCHANGER, X1C, check_case};

#[test]
fn shared_low_z_collision_volume_reroutes_organic_tree_branches() {
    check_case(&ExclusionCase {
        label: "shared-low-z",
        preset: X1C,
        center: (128.0, 128.0),
        raft_only_box: false,
        machine_overrides: &[
            ("bed_exclude_volume_mode", json!("shared")),
            (
                "bed_exclude_volumes",
                json!("0..4.0;135x118,150x118,150x138,135x138"),
            ),
        ],
        process_overrides: &[],
    });
}

#[test]
fn shared_raft_and_organic_tree_respect_collision_volume() {
    check_case(&ExclusionCase {
        label: "shared-raft2",
        preset: X1C,
        center: (128.0, 128.0),
        raft_only_box: false,
        machine_overrides: &[
            ("bed_exclude_volume_mode", json!("shared")),
            (
                "bed_exclude_volumes",
                json!("0..5.0;135x118,150x118,150x138,135x138"),
            ),
        ],
        process_overrides: &[("raft_layers", json!("2"))],
    });
}

#[test]
fn shared_raft_only_organic_tree_trimmed_by_collision_volume() {
    check_case(&ExclusionCase {
        label: "shared-raft-only",
        preset: X1C,
        center: (128.0, 128.0),
        raft_only_box: true,
        machine_overrides: &[
            ("bed_exclude_volume_mode", json!("shared")),
            (
                "bed_exclude_volumes",
                json!("0..2.0;139x114,146x114,146x142,139x142"),
            ),
        ],
        process_overrides: &[
            ("raft_layers", json!("2")),
            ("raft_first_layer_expansion", json!("5")),
        ],
    });
}

#[test]
fn per_extruder_interface_collision_volume_applies_when_interface_enabled() {
    check_case(&ExclusionCase {
        label: "perext-iface-active",
        preset: TOOLCHANGER,
        center: (175.0, 175.0),
        raft_only_box: false,
        machine_overrides: &[
            ("bed_exclude_volume_mode", json!("per_extruder")),
            (
                "extruder_bed_exclude_volumes",
                json!(["", "0..15.0;182x165,197x165,197x185,182x185", "", "", ""]),
            ),
        ],
        process_overrides: &[
            ("enable_prime_tower", json!("0")),
            ("support_filament", json!("1")),
            ("support_interface_filament", json!("2")),
        ],
    });
}

#[test]
fn per_extruder_interface_collision_volume_ignored_when_interface_disabled() {
    check_case(&ExclusionCase {
        label: "perext-iface-zero",
        preset: TOOLCHANGER,
        center: (175.0, 175.0),
        raft_only_box: false,
        machine_overrides: &[
            ("bed_exclude_volume_mode", json!("per_extruder")),
            (
                "extruder_bed_exclude_volumes",
                json!(["", "0..15.0;182x165,197x165,197x185,182x185", "", "", ""]),
            ),
        ],
        process_overrides: &[
            ("enable_prime_tower", json!("0")),
            ("support_filament", json!("1")),
            ("support_interface_filament", json!("2")),
            ("support_interface_top_layers", json!("0")),
            ("support_interface_bottom_layers", json!("0")),
        ],
    });
}

#[test]
fn toolhead_offset_collision_volume_applies_to_dual_extruder_organic_tree() {
    check_case(&ExclusionCase {
        label: "thoff-dual",
        preset: TOOLCHANGER,
        center: (175.0, 175.0),
        raft_only_box: false,
        machine_overrides: &[
            ("bed_exclude_volume_mode", json!("toolhead_offset")),
            (
                "bed_exclude_volumes",
                json!("0..15.0;182x165,197x165,197x185,182x185"),
            ),
            (
                "extruder_offset",
                json!(["0x0", "10x0", "-10x0", "0x0", "0x0"]),
            ),
        ],
        process_overrides: &[
            ("enable_prime_tower", json!("0")),
            ("support_filament", json!("1")),
            ("support_interface_filament", json!("2")),
        ],
    });
}

#[test]
fn bambu_h2d_dual_nozzle_organic_tree_respects_per_extruder_collision_volume() {
    check_case(&ExclusionCase {
        label: "h2d-perext-e1",
        preset: H2D,
        center: (175.0, 160.0),
        raft_only_box: false,
        machine_overrides: &[
            ("bed_exclude_volume_mode", json!("per_extruder")),
            (
                "extruder_bed_exclude_volumes",
                json!(["0..12.0;182x150,197x150,197x170,182x170", ""]),
            ),
        ],
        process_overrides: &[
            ("enable_prime_tower", json!("0")),
            ("support_filament", json!("1")),
            ("support_interface_filament", json!("2")),
        ],
    });
}

#[test]
fn legacy_bed_exclude_area_leaves_organic_tree_unchanged() {
    check_case(&ExclusionCase {
        label: "legacy-area-ctrl",
        preset: X1C,
        center: (128.0, 128.0),
        raft_only_box: false,
        machine_overrides: &[(
            "bed_exclude_area",
            json!(["154x118", "168x118", "168x138", "154x138"]),
        )],
        process_overrides: &[
            ("tree_support_auto_brim", json!("0")),
            ("tree_support_brim_width", json!("8")),
        ],
    });
}
