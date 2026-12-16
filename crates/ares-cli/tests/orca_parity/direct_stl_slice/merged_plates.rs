use super::{
    positional::{Expected::*, *},
    stock::*,
};

const SAVED_B: &str = "mesh-edge-pairing/cube-control.3mf";
const SAVED_T: &str = "custom-gcode-overview/two-plates.3mf";
const SAVED_X: &str = "bbl-layer-object-labels/two-object.3mf";
const PLAIN: &str = "export-stl-plain-raw/plain.3mf";
const MULTI: &str = "export-stl-plain-raw/multi.3mf";

macro_rules! merged_case {
    ($name:ident: $profiles:expr, $selection:expr, $arrange:expr, $inputs:expr => $expected:expr) => {
        #[test]
        fn $name() {
            compare($profiles, $selection, $arrange, &$inputs, $expected);
        }
    };
}

merged_case!(e3_saved_b_then_stl_select_2: Some(ENDER_3), 2, None, [SAVED_B, CUBE] => Unmatched);

merged_case!(e3_saved_t_then_stl_select_0: Some(ENDER_3), 0, None, [SAVED_T, CUBE] => Slice(36));
merged_case!(e3_saved_t_then_stl_select_1: Some(ENDER_3), 1, None, [SAVED_T, CUBE] => Slice(24));
merged_case!(e3_saved_t_then_stl_select_2: Some(ENDER_3), 2, None, [SAVED_T, CUBE] => Unmatched);
merged_case!(x1c_saved_t_then_stl_select_0: Some(X1_CARBON), 0, None, [SAVED_T, CUBE] => Slice(36));
merged_case!(x1c_saved_t_then_stl_select_1: Some(X1_CARBON), 1, None, [SAVED_T, CUBE] => Slice(24));
merged_case!(none_saved_t_then_stl_select_0: None, 0, None, [SAVED_T, CUBE] => Slice(36));
merged_case!(none_saved_t_then_stl_select_1: None, 1, None, [SAVED_T, CUBE] => Slice(24));

merged_case!(e3_saved_t_then_obj_select_0: Some(ENDER_3), 0, None, [SAVED_T, TOWER] => Slice(60));
merged_case!(e3_saved_t_then_obj_select_1: Some(ENDER_3), 1, None, [SAVED_T, TOWER] => Slice(48));
merged_case!(e3_saved_t_then_plain_select_0: Some(ENDER_3), 0, None, [SAVED_T, PLAIN] => Slice(36));
merged_case!(e3_saved_t_then_plain_select_1: Some(ENDER_3), 1, None, [SAVED_T, PLAIN] => Slice(24));
merged_case!(e3_saved_t_then_multi_select_0: Some(ENDER_3), 0, None, [SAVED_T, MULTI] => Slice(48));
merged_case!(e3_saved_t_then_multi_select_1: Some(ENDER_3), 1, None, [SAVED_T, MULTI] => Slice(36));

merged_case!(x1c_saved_x_then_stl_select_0: Some(X1_CARBON), 0, None, [SAVED_X, CUBE] => Slice(36));
merged_case!(x1c_saved_x_then_stl_select_1: Some(X1_CARBON), 1, None, [SAVED_X, CUBE] => Slice(36));
merged_case!(none_saved_x_then_stl_select_0: None, 0, None, [SAVED_X, CUBE] => Slice(36));
merged_case!(none_saved_x_then_stl_select_1: None, 1, None, [SAVED_X, CUBE] => Slice(36));
merged_case!(e3_saved_x_then_stl_select_0: Some(ENDER_3), 0, None, [SAVED_X, CUBE] => Failure(-64));
merged_case!(e3_saved_x_then_stl_select_1: Some(ENDER_3), 1, None, [SAVED_X, CUBE] => Failure(-64));
merged_case!(e3_saved_x_then_stl_select_2: Some(ENDER_3), 2, None, [SAVED_X, CUBE] => Unmatched);
merged_case!(e3_saved_x_then_obj_select_0: Some(ENDER_3), 0, None, [SAVED_X, TOWER] => Failure(-64));
merged_case!(e3_saved_x_then_plain_select_0: Some(ENDER_3), 0, None, [SAVED_X, PLAIN] => Failure(-64));

merged_case!(k3_saved_b_then_stl_select_0: Some(KOBRA_3), 0, None, [SAVED_B, CUBE] => Failure(-52));
merged_case!(k3_saved_b_then_stl_select_1: Some(KOBRA_3), 1, None, [SAVED_B, CUBE] => Failure(-52));
merged_case!(k3_saved_t_then_stl_select_0: Some(KOBRA_3), 0, None, [SAVED_T, CUBE] => Failure(-52));
merged_case!(k3_saved_t_then_stl_select_1: Some(KOBRA_3), 1, None, [SAVED_T, CUBE] => Failure(-52));
merged_case!(k3_saved_x_then_stl_select_0: Some(KOBRA_3), 0, None, [SAVED_X, CUBE] => Failure(-52));
merged_case!(k3_saved_x_then_stl_select_1: Some(KOBRA_3), 1, None, [SAVED_X, CUBE] => Failure(-52));

merged_case!(e3_saved_b_then_stl_arrange_0: Some(ENDER_3), 0, Some(0), [SAVED_B, CUBE] => Failure(-52));
merged_case!(e3_saved_t_then_stl_arrange_0: Some(ENDER_3), 0, Some(0), [SAVED_T, CUBE] => Failure(-52));
merged_case!(e3_saved_t_then_stl_arrange_1: Some(ENDER_3), 0, Some(1), [SAVED_T, CUBE] => Slice(36));
merged_case!(x1c_saved_t_then_stl_arrange_0: Some(X1_CARBON), 0, Some(0), [SAVED_T, CUBE] => Failure(-52));
merged_case!(x1c_saved_t_then_stl_arrange_1: Some(X1_CARBON), 0, Some(1), [SAVED_T, CUBE] => Slice(36));
merged_case!(x1c_saved_t_then_stl_select_1_arrange_0: Some(X1_CARBON), 1, Some(0), [SAVED_T, CUBE] => Failure(-52));
merged_case!(x1c_saved_t_then_stl_select_1_arrange_1: Some(X1_CARBON), 1, Some(1), [SAVED_T, CUBE] => Slice(24));
merged_case!(x1c_saved_x_then_stl_arrange_0: Some(X1_CARBON), 0, Some(0), [SAVED_X, CUBE] => Failure(-52));
merged_case!(x1c_saved_x_then_stl_arrange_1: Some(X1_CARBON), 0, Some(1), [SAVED_X, CUBE] => Slice(36));
merged_case!(e3_saved_x_then_stl_arrange_0: Some(ENDER_3), 0, Some(0), [SAVED_X, CUBE] => Failure(-52));
merged_case!(e3_saved_x_then_stl_arrange_1: Some(ENDER_3), 0, Some(1), [SAVED_X, CUBE] => Failure(-64));

merged_case!(e3_saved_b_then_stl_and_stl_select_0: Some(ENDER_3), 0, None, [SAVED_B, CUBE, CUBE] => Slice(36));
merged_case!(e3_saved_b_then_stl_and_stl_select_1: Some(ENDER_3), 1, None, [SAVED_B, CUBE, CUBE] => Slice(36));
