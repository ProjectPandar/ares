use crate::runner::{native_api_cli::NativeCase, native_stream_case};

const SUPPORT_CAPS: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-type1-tower/support-caps.3mf");
const FLIPPED: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-type1-tower/support-caps-flipped.3mf");
const TOOLCHANGE_CAPS: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-type1-tower/support-caps-toolchange.3mf");
const VARIANT_CAPS: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-type1-tower/support-caps-extruder-variant.3mf");
const INTERFACE_CAPS: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-type1-tower/support-caps-tower-interface.3mf");
const END_MAX_LAYER_Z_CAPS: &[u8] = include_bytes!(
    "../../../../../tests/parity/bbl-type1-tower/support-caps-filament-end-max-layer-z.3mf"
);
const END_MAX_LAYER_Z_H2C: &[u8] = include_bytes!(
    "../../../../../tests/parity/bbl-type1-tower/h2c-direct-filament-end-max-layer-z.3mf"
);
const START_LAYER_CAPS: &[u8] = include_bytes!(
    "../../../../../tests/parity/bbl-type1-tower/support-caps-filament-start-layer.3mf"
);
const PLA_CAPS: &[u8] = include_bytes!("../../../../../tests/parity/bbl-type1-tower/pla-caps.3mf");
const SHORT_SUPPORT: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-type1-tower/support-short.3mf");
const STOCK_PLA: &[u8] = include_bytes!("../../../../../tests/parity/bbl-type1-tower/enabled.3mf");
const STOCK_SUPPORT: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-type1-tower/two-categories.3mf");

fn x_extrusion_row(line: &str) -> Option<(f64, bool)> {
    let mut fields = line.split_ascii_whitespace();
    if fields.next()? != "G1" {
        return None;
    }
    let mut x = None;
    let mut extrusion = false;
    let mut slow = false;
    for field in fields {
        if let Some(value) = field.strip_prefix('X') {
            x = value.parse::<f64>().ok();
        } else if let Some(value) = field.strip_prefix('E') {
            extrusion = value.parse::<f64>().is_ok_and(|e| e > 0.0);
        } else {
            slow |= field == "F1200";
        }
    }
    Some((x.filter(|_| extrusion)?, slow))
}

fn slow_raster_x(gcode: &str, z: &str) -> Option<[f64; 2]> {
    let z = format!("\n; Z_HEIGHT: {z}\n");
    let (_, layer) = gcode.split_once(&z)?;
    let (layer, _) = layer.split_once("\n; CHANGE_LAYER\n")?;
    assert!(!layer.contains("; CP TOOLCHANGE START"));
    layer
        .split("\n; CP EMPTY GRID START\n")
        .skip(1)
        .find_map(|rest| {
            let (grid, _) = rest.split_once("\n; CP EMPTY GRID END\n")?;
            let mut rows = grid.lines().filter_map(x_extrusion_row);
            let (first, true) = rows.next()? else {
                return None;
            };
            Some([first, rows.next()?.0])
        })
}

fn check(label: &str, project: &[u8], sha: &str, witness: impl Fn(&NativeCase, &NativeCase)) {
    native_stream_case::check(
        (
            "type1-category-finish-blocks",
            &[
                "GCode/WipeTower.cpp:4632-4685",
                "GCode/WipeTower.cpp:5000-5087",
                "GCode/WipeTower.cpp:4117-4218",
            ],
        ),
        label,
        project,
        sha,
        (true, witness),
    );
}

#[test]
fn category_transition_prints_slow_rasters_on_consecutive_layers() {
    check(
        "support-caps",
        SUPPORT_CAPS,
        "f912c11f2f63da263bc87bf54e1cd256484f55679f01f4649d2039e1a742662c",
        |native, _| {
            let [first_left, first_right] = slow_raster_x(&native.native, "0.6").unwrap();
            let [next_right, next_left] = slow_raster_x(&native.native, "0.8").unwrap();
            assert!(first_left < first_right && next_left < next_right);
        },
    );
}

#[test]
fn same_category_cap_filament_keeps_ordinary_grid() {
    check(
        "pla-caps",
        PLA_CAPS,
        "4deafda52cad33ebae1fd57650b5f4a89e678fd1356b3da8893e0a992ccc28b4",
        |native, _| {
            assert!(slow_raster_x(&native.native, "0.6").is_none());
            assert!(slow_raster_x(&native.native, "0.8").is_none());
        },
    );
}

#[test]
fn stock_pla_tower_preserves_finish_blocks() {
    check(
        "stock-pla",
        STOCK_PLA,
        "ab00b9040c3ccc1c10490a220880b87108aed7edd3a19926b8e7967f1287e506",
        |_, _| {},
    );
}

#[test]
fn continuously_used_categories_preserve_finish_blocks() {
    check(
        "stock-two-categories",
        STOCK_SUPPORT,
        "09d8037066427023093b02b068e7c29dd36acb27d9680d173f82925e6eb42f3a",
        |_, _| {},
    );
}

#[test]
fn shorter_support_object_preserves_finish_blocks() {
    check(
        "support-short",
        SHORT_SUPPORT,
        "41e99a69ada93e5f0e4ce7aaf494536c4f1ce593c0c3ceb8c650627529f8475e",
        |_, _| {},
    );
}

#[test]
fn flipped_support_caps_matches_native_both_streams() {
    check(
        "support-caps-flipped",
        FLIPPED,
        "01c620996e489f3b5200d96901b805223bbcf14ad2b16815056d65e608e4d557",
        |_, _| {},
    );
}

#[test]
fn toolchange_support_caps_matches_native_both_streams() {
    check(
        "support-caps-toolchange",
        TOOLCHANGE_CAPS,
        "c01e612c0d7c7bd6f576f3b52cd99ec3f2537b00767af5aec8ad65e6ef3af5eb",
        |_, _| {},
    );
}

#[test]
fn variant_support_caps_matches_native_both_streams() {
    check(
        "support-caps-extruder-variant",
        VARIANT_CAPS,
        "42deddd71d5cf6ceaa487621cf42047040ea0939331bf8172649a21ae0ef3a3b",
        |_, _| {},
    );
}

#[test]
fn interface_support_caps_matches_native_both_streams() {
    check(
        "support-caps-tower-interface",
        INTERFACE_CAPS,
        "44d2c0c174cef070f6c4ab52f7b8f2cf542e3c58d5b34ec76e95309e9d6fac95",
        |_, _| {},
    );
}

#[test]
fn filament_end_max_layer_z_support_caps_matches_native_both_streams() {
    check(
        "support-caps-filament-end-max-layer-z",
        END_MAX_LAYER_Z_CAPS,
        "b6c49d9fa79695efc099cb951c0a4af47589525d8376df94c9ed7c75f4311e9e",
        |_, _| {},
    );
}

#[test]
fn filament_end_max_layer_z_h2c_direct_matches_native_both_streams() {
    check(
        "h2c-direct-filament-end-max-layer-z",
        END_MAX_LAYER_Z_H2C,
        "5b50dc6cb8c2b2814cc9dc396a6dfd5d2e7ef5bb7193e773ffb8f074e9ddee8b",
        |_, _| {},
    );
}

#[test]
fn filament_start_layer_support_caps_matches_native_both_streams() {
    check(
        "support-caps-filament-start-layer",
        START_LAYER_CAPS,
        "04fcecddfcc08f603629a6fd988c4d46e002fae45eb21f4b4ee32753c4d49c36",
        |_, _| {},
    );
}
