use crate::runner::{native_api_cli::NativeCase, native_stream_case};

fn check(label: &str, project: &[u8], sha: &str, witness: impl Fn(&str)) {
    native_stream_case::check(
        (
            "type1-contact-block-priming",
            &[
                "GCode/WipeTower.cpp:4187-4205",
                "GCode/WipeTower.cpp:4217-4218",
                "GCode.cpp:1226,1513-1518",
            ],
        ),
        label,
        project,
        sha,
        (true, |native: &NativeCase, _| witness(&native.native)),
    );
}

fn contact_grid<'a>(gcode: &'a str, entry: &str) -> &'a str {
    let (_, layers) = gcode.split_once("\n; Z_HEIGHT: 0.6\n").unwrap();
    let (layer, _) = layers.split_once("\n; CHANGE_LAYER\n").unwrap();
    assert!(!layer.contains("; CP TOOLCHANGE START"));
    let (_, after_entry) = layer.split_once(entry).unwrap();
    let (_, after_start) = after_entry.split_once("\n; CP EMPTY GRID START\n").unwrap();
    after_start.split_once("\n; CP EMPTY GRID END\n").unwrap().0
}

#[test]
fn interface_contact_moves_outward_heats_primes_and_restores_temperature() {
    check(
        "support-caps-on",
        include_bytes!("../../../../../tests/parity/bbl-type1-tower/support-caps-on.3mf"),
        "2cfe0368d2c14fa6f106190be75fa40effdea8c106c3bf89eb0b6944065ae6a4",
        |gcode| {
            let grid = contact_grid(gcode, "\nG1  X52.516 Y220.449\n");
            assert!(grid.contains("\nM109 T0 S240 N0\nG1 E2.0000 F100\n"));
            assert!(grid.ends_with("\nM400\nM104 T0 S220 N0"));
        },
    );
}

#[test]
fn equal_temperature_contact_still_primes_with_configured_length() {
    check(
        "support-caps-equal-temp",
        include_bytes!("../../../../../tests/parity/bbl-type1-tower/support-caps-equal-temp.3mf"),
        "f65be6c6f68421105153e097accb37a9a9df49c8646bb47b63018669d33f9597",
        |gcode| {
            let grid = contact_grid(gcode, "\nG1  X52.516 Y220.449\n");
            assert!(grid.contains("\nG1 E3.2500 F100\n"));
            assert!(
                !grid
                    .lines()
                    .any(|line| line.starts_with("M109") || line.starts_with("M104"))
            );
        },
    );
}

#[test]
fn contact_entry_clamps_to_the_printable_bed_edge() {
    check(
        "support-caps-bed-clamp",
        include_bytes!("../../../../../tests/parity/bbl-type1-tower/support-caps-bed-clamp.3mf"),
        "8e37784109e5610182a8b13aab24155ed0d478ea4a9c920818a7014993fb64c2",
        |gcode| {
            let grid = contact_grid(gcode, "\nG1  X256.000 Y220.449\n");
            assert!(grid.contains("\nG1 E2.0000 F100\n"));
            assert!(grid.contains("\nG1  X17.516  E9.0639 F1200\n"));
        },
    );
}

#[test]
fn disabling_tower_interfaces_preserves_the_support_cap_stream() {
    check(
        "support-caps-off",
        include_bytes!("../../../../../tests/parity/bbl-type1-tower/support-caps.3mf"),
        "f912c11f2f63da263bc87bf54e1cd256484f55679f01f4649d2039e1a742662c",
        |gcode| {
            let grid = contact_grid(gcode, "\nG1  X42.516 Y220.449\n");
            assert!(!grid.lines().any(|line| line.starts_with("G1 E")));
        },
    );
}

#[test]
fn enabling_tower_interfaces_preserves_same_category_cap_stream() {
    check(
        "pla-caps-on",
        include_bytes!("../../../../../tests/parity/bbl-type1-tower/pla-caps-on.3mf"),
        "24e7704ac5eb71f503cd7ab79ddc93cc0720ff1b21204e29cb0c3ce883b1655e",
        |_| {},
    );
}

#[test]
fn disabling_tower_interfaces_preserves_same_category_cap_stream() {
    check(
        "pla-caps-off",
        include_bytes!("../../../../../tests/parity/bbl-type1-tower/pla-caps.3mf"),
        "4deafda52cad33ebae1fd57650b5f4a89e678fd1356b3da8893e0a992ccc28b4",
        |_| {},
    );
}

#[test]
fn enabling_tower_interfaces_preserves_continuous_category_stream() {
    check(
        "whole-cubes-on",
        include_bytes!("../../../../../tests/parity/bbl-type1-tower/whole-cubes-on.3mf"),
        "36f53165550240968b156b004f593d92206a33fae6837864becdc04eaac8102e",
        |_| {},
    );
}

#[test]
fn disabling_tower_interfaces_preserves_continuous_category_stream() {
    check(
        "whole-cubes-off",
        include_bytes!("../../../../../tests/parity/bbl-type1-tower/whole-cubes-off.3mf"),
        "fb21aa70e9fa7f5a2d44e6ec4ba25ea7c0d73a81195e987a7c6823c23bebb536",
        |_| {},
    );
}
