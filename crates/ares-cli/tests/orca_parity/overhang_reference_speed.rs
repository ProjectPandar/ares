use crate::runner::native_stream_case;

const UPSTREAM: &[&str] = &["GCode.cpp:9697-9699", "ExtrusionEntity.hpp:62-77"];

fn check(label: &str, project: &[u8], digest: &str) {
    native_stream_case::check(
        ("overhang-reference-speed", UPSTREAM),
        label,
        project,
        digest,
        (false, |reference, replay| {
            for case in [reference, replay] {
                let (_, layer) = case.native.split_once(";Z:0.4\n").unwrap();
                let (layer, _) = layer.split_once(";LAYER_CHANGE\n").unwrap();
                let (before, _) = layer.split_once("G1 X90.281 Y86.655 E.01357\n").unwrap();
                let role = before.lines().rev().find(|line| line.starts_with(";TYPE:"));
                let feed = before.lines().rev().find_map(|line| {
                    line.strip_prefix("G1 ")?
                        .split_ascii_whitespace()
                        .find_map(|word| word.strip_prefix('F'))
                });
                assert_eq!(role, Some(";TYPE:Overhang wall"), "{:?}", case.root);
                assert_eq!(feed, Some("1200"), "{:?}", case.root);
            }
        }),
    );
}

#[test]
fn percentage_overhang_uses_inner_wall_reference_speed() {
    check(
        "mini-percent40",
        include_bytes!("../../../../tests/parity/overhang-reference-speed/mini-percent40.3mf"),
        "3925b2479d9e9c37436e20ab961c49142d30f3d95e37f1d4522521587ed6a48e",
    );
}

#[test]
fn absolute_overhang_speed_matches_native() {
    check(
        "mini-absolute20",
        include_bytes!("../../../../tests/parity/overhang-reference-speed/mini-absolute20.3mf"),
        "f88700b6c8137d1a839f5801a27bb585aaa0ebe3249e748e7a41c57266e2aeda",
    );
}
