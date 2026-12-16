//! OrcaSlicer 2.5.0 `PerimeterGenerator.cpp:1722–1784,2021–2024,2068–2099`.

use super::top_wall_expansion::{Project, RIB, X1C};

#[test]
fn x1c_direct() {
    X1C.direct("classic-x1c", "0.5", &[]);
}

#[test]
fn x1c_native_resave() {
    X1C.resaved("classic-resave", "0.5");
}

#[test]
fn k1_reclaimed_area_excludes_printed_gap_fill() {
    let k1 = Project {
        stock: include_bytes!(
            "../../../../tests/parity/fixed-surface-layer-direction/k1-stock.3mf"
        ),
        digest: "f7488a9b1530e2649282249f2506d58db7e1b08609bd573f4f94a8cf7e7dfe35",
    };
    k1.direct("classic-gap", "0.5", &[]);
}

#[test]
fn stepped_rib_drops_fully_covered_inner_loop() {
    RIB.direct(
        "classic-rib",
        "0.5",
        &["--only-one-wall-top=1", "--wall-generator", "classic"],
    );
}

#[test]
fn zero_expansion() {
    X1C.direct("classic-zero", "0", &[]);
}

#[test]
fn all_walls_on_top() {
    X1C.direct("classic-off", "0.5", &["--only-one-wall-top=0"]);
}
