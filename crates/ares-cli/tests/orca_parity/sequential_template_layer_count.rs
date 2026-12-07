//! GCode.cpp::_do_export:2484-2528,2890 binds the mode-dependent layer total.

use crate::runner::native_stream_case;

const DIR: &str = "sequential-template-layer-count";
const UPSTREAM: &[&str] = &[
    "GCode.cpp::_do_export:2484-2528 m_layer_count;:2890 total_layer_count",
    "GCode.cpp::process_layer:4677-4684 layer_change_gcode",
];

fn assert_native(native: &str, printer: &str, sequence: &str, total: usize, offset: &str) {
    for marker in [
        format!("; printer_model = {printer}\n"),
        format!("; print_sequence = {sequence}\n"),
        format!("; total layer number: {total}\n"),
        format!("; extruder_offset = {offset}\n"),
        "; model label id: 45,56\n".to_owned(),
        "; printing object overhang.obj id:0 copy 0\n".to_owned(),
        "; printing object cube_with_hole.obj id:1 copy 0\n".to_owned(),
    ] {
        assert!(
            native.contains(&marker),
            "Native witness missing {marker:?}"
        );
    }
    let actual = native
        .lines()
        .filter_map(|line| line.strip_prefix("; layer num/total_layer_count: "))
        .collect::<Vec<_>>();
    let expected = (1..=total)
        .map(|layer| format!("{layer}/{total}"))
        .collect::<Vec<_>>();
    assert_eq!(actual, expected, "Native layer-template sequence");
}

const LAYER_HEIGHT_SOURCE: (&str, &[&str]) = (
    "layer-change-max-z",
    &["GCode.cpp::process_layer_change_gcode:6106–6112"],
);

#[test]
fn kobra3_layer_change_max_z_matches_native() {
    native_stream_case::check(
        LAYER_HEIGHT_SOURCE,
        "max-z",
        include_bytes!("../../../../tests/parity/layer-change-max-z/kobra3-max-z.3mf"),
        "de1e8257a75d3477f6606dcaa06a97ad451eda136928a74a330802fd8a155ef6",
        (false, |reference, _| {
            assert!(
                reference
                    .native
                    .contains("\n; AFTER_LAYER_CHANGE 62 @ 0.2mm\n; height probe 9.96\n")
            );
        }),
    );
}

#[test]
fn kobra3_layer_change_current_z_matches_native() {
    native_stream_case::check(
        LAYER_HEIGHT_SOURCE,
        "current-z",
        include_bytes!("../../../../tests/parity/layer-change-max-z/kobra3-current-z.3mf"),
        "043eea526ccb8c12eaa684cc4ecd7bcee18f93b4902665bfe5772119cb059090",
        (false, |reference, _| {
            assert!(
                reference
                    .native
                    .contains("\n; AFTER_LAYER_CHANGE 62 @ 0.2mm\n; height probe 0.2\n")
            );
        }),
    );
}

// GCodeWriter.cpp:1259-1270 emits live spiral-lift operands, not fixed coordinates.
fn has_spiral_lift(native: &str) -> bool {
    native
        .lines()
        .zip(native.lines().skip(1))
        .any(|(plane, arc)| {
            let mut words = arc.split_ascii_whitespace();
            plane == "G17"
                && words.next() == Some("G3")
                && ['Z', 'I', 'J'].into_iter().all(|prefix| {
                    words
                        .next()
                        .and_then(|word| word.strip_prefix(prefix))
                        .and_then(|value| value.parse::<f64>().ok())
                        .is_some_and(f64::is_finite)
                })
                && words.next() == Some("P1")
        })
}

#[test]
fn sequential_template_layer_count_a1_byobject() {
    native_stream_case::check(
        (DIR, UPSTREAM),
        "a1-byobject",
        include_bytes!("../../../../tests/parity/sequential-template-layer-count/a1-byobject.3mf"),
        "b436ba663498652206663fb1f276c7d972f09b5b6fccad15e1d998aeeb53e138",
        (false, |reference, replay| {
            for case in [reference, replay] {
                assert_native(&case.native, "Bambu Lab A1", "by object", 81, "0x0");
            }
        }),
    );
}

#[test]
fn sequential_template_layer_count_a1_bylayer_control() {
    native_stream_case::check(
        (DIR, UPSTREAM),
        "a1-bylayer-control",
        include_bytes!("../../../../tests/parity/sequential-template-layer-count/a1-bylayer.3mf"),
        "4f0e4606b6725a207c07378093e3e169fa7610bb50cd8e24969ca50d3e1b5ace",
        (false, |reference, replay| {
            for case in [reference, replay] {
                assert_native(&case.native, "Bambu Lab A1", "by layer", 50, "0x0");
            }
        }),
    );
}

#[test]
fn sequential_origin_writer_frame_p1s_byobject_target() {
    native_stream_case::check(
        (
            DIR,
            &[
                "GCode.cpp::travel_to:7480-7506",
                "GCode.cpp::point_to_gcode:8124-8128",
                "GCode.cpp::set_origin:5659-5669",
            ],
        ),
        "p1s-byobject-target",
        include_bytes!("../../../../tests/parity/sequential-origin-writer-frame/p1s-byobject.3mf"),
        "ee453de3eb3734ae1db55c83e87180574ee232157f5549d5b3594349de40c933",
        (false, |reference, replay| {
            for case in [reference, replay] {
                assert_native(&case.native, "Bambu Lab P1S", "by object", 81, "0x2");
            }
        }),
    );
}

#[test]
fn sequential_origin_writer_frame_p1s_zero_offset_control() {
    native_stream_case::check(
        (
            DIR,
            &[
                "GCode.cpp::travel_to:7480-7506",
                "GCode.cpp::point_to_gcode:8124-8128",
                "GCode.cpp::set_origin:5659-5669",
            ],
        ),
        "p1s-zero-offset-control",
        include_bytes!(
            "../../../../tests/parity/sequential-origin-writer-frame/p1s-byobject-zero-offset.3mf"
        ),
        "890ed27ecac34cdf643e72a83f47bf3f9077ab970cdf9cc18d8d4d7ea0d831b3",
        (false, |reference, replay| {
            for case in [reference, replay] {
                assert_native(&case.native, "Bambu Lab P1S", "by object", 81, "0x0");
            }
        }),
    );
}

#[test]
fn sequential_origin_writer_frame_a1_byobject_control() {
    native_stream_case::check(
        (DIR, &["GCode.cpp::travel_to:7480-7506"]),
        "a1-byobject-control",
        include_bytes!("../../../../tests/parity/sequential-template-layer-count/a1-byobject.3mf"),
        "b436ba663498652206663fb1f276c7d972f09b5b6fccad15e1d998aeeb53e138",
        (false, |reference, replay| {
            for case in [reference, replay] {
                assert_native(&case.native, "Bambu Lab A1", "by object", 81, "0x0");
            }
        }),
    );
}

#[test]
fn sequential_template_layer_count_p1s_bylayer_control() {
    native_stream_case::check(
        (DIR, UPSTREAM),
        "p1s-bylayer-control",
        include_bytes!("../../../../tests/parity/auto-lift-query-frame/project.3mf"),
        "f22c2132032860447369a3b8d29291230108f20ef1030cb532447cfb90ae31dd",
        (false, |reference, replay| {
            for case in [reference, replay] {
                assert_native(&case.native, "Bambu Lab P1S", "by layer", 50, "0x2");
                assert!(
                    has_spiral_lift(&case.native),
                    "Native lacks an adjacent G17/G3 spiral-lift pair"
                );
            }
        }),
    );
}
