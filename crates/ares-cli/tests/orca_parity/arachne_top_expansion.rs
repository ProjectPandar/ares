//! OrcaSlicer 2.5.0 `PerimeterGenerator.cpp:674–764,2834–2876`.

use super::top_wall_expansion::{Project, RIB, X1C};

#[test]
fn partially_covered_walls_clip_and_rejoin() {
    let walls = Project {
        stock: include_bytes!(
            "../../../../tests/parity/wall-generator-arachne/x1c-wall-generator-arachne.3mf"
        ),
        digest: "c93f999d6ac47509ecf1f6a7c194df49bdba5a87099c261ba51e28d6200bcc98",
    };
    walls.direct("arachne-partial", "0.5", &[]);
}

#[test]
fn stepped_rib_drops_fully_covered_inner_wall() {
    RIB.direct("arachne-rib", "0.5", &["--only-one-wall-top=1"]);
}

#[test]
fn grazing_wall_stays_whole() {
    X1C.direct("arachne-graze", "0.5", &["--wall-generator", "arachne"]);
}

#[test]
fn zero_expansion() {
    X1C.direct("arachne-zero", "0", &["--wall-generator", "arachne"]);
}

#[test]
fn all_walls_on_top() {
    RIB.direct("arachne-off", "0.5", &[]);
}
