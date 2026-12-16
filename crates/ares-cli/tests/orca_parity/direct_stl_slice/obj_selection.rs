use super::{
    positional::{Expected::*, compare},
    stock::*,
};

const TOWER: &str = "layer-fan-priority/step-tower.obj";
const SHORT_FACE: &str = "model-load/short-face.obj";

macro_rules! selection_cases {
    ($($case:ident: $profiles:expr, $plate:literal, $arrange:expr, $model:expr => $expected:expr;)+) => {
        $(
            #[test]
            fn $case() {
                compare($profiles, $plate, $arrange, &[$model], $expected);
            }
        )+
    };
}

selection_cases! {
    defaults_all: None, 0, None, TOWER => Failure(-51);
    defaults_first: None, 1, None, TOWER => Failure(-51);
    defaults_keep_all: None, 0, Some(0), TOWER => Failure(-51);
    defaults_keep_first: None, 1, Some(0), TOWER => Failure(-51);
    defaults_arrange_all: None, 0, Some(1), TOWER => Failure(-51);
    defaults_arrange_first: None, 1, Some(1), TOWER => Failure(-51);
    defaults_unmatched: None, 2, None, TOWER => Unmatched;
    ender_unmatched: Some(ENDER_3), 2, None, TOWER => Unmatched;
    x1_carbon_unmatched: Some(X1_CARBON), 2, None, TOWER => Unmatched;
    kobra_unmatched: Some(KOBRA_3), 2, None, TOWER => Unmatched;
    x1_carbon_keep_all: Some(X1_CARBON), 0, Some(0), TOWER => Failure(-64);
    x1_carbon_keep_first: Some(X1_CARBON), 1, Some(0), TOWER => Failure(-64);
    x1_carbon_arrange_all: Some(X1_CARBON), 0, Some(1), TOWER => Slice(36);
    x1_carbon_arrange_first: Some(X1_CARBON), 1, Some(1), TOWER => Slice(36);
    defaults_short_all: None, 0, None, SHORT_FACE => Failure(-6);
    defaults_short_first: None, 1, None, SHORT_FACE => Failure(-6);
    defaults_short_unmatched: None, 2, None, SHORT_FACE => Failure(-6);
    loaded_short_all: Some(ENDER_3), 0, None, SHORT_FACE => Failure(-6);
    loaded_short_first: Some(ENDER_3), 1, None, SHORT_FACE => Failure(-6);
    loaded_short_unmatched: Some(ENDER_3), 2, None, SHORT_FACE => Failure(-6);
    long_face: Some(ENDER_3), 1, None, "model-load/long-face.obj" => Failure(-6);
    vertex_index: Some(ENDER_3), 1, None, "model-load/out-of-range-position.obj" => Failure(-6);
    empty_mesh: Some(ENDER_3), 1, None, "model-load/empty-mesh.obj" => Failure(-6);
}
