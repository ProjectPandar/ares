use super::{compare_prepared_project, unchanged::saved_project};

macro_rules! split_shells {
    ($case:ident, $fixture:literal $(, $indexed:ident)?) => {
        mod $case {
            const FIXTURE: &str = concat!("mesh-edge-pairing/", $fixture, ".3mf");

            fn compare_stl(plural: bool) {
                if let Some(runner) = super::saved_project(FIXTURE) {
                    super::compare_prepared_project(
                        &runner,
                        stringify!($case),
                        plural,
                        true,
                        &["obj_1_cube10.stl"],
                    );
                }
            }

            #[test]
            fn repair_exports_split_shell_face_order_to_stl() {
                compare_stl(false);
            }

            #[test]
            fn repair_exports_split_shell_face_order_to_stls() {
                compare_stl(true);
            }

            $(
                #[test]
                fn $indexed() {
                    if let Some(runner) = super::saved_project(FIXTURE) {
                        super::super::unchanged::compare_3mf(&runner, stringify!($case));
                    }
                }
            )?
        }
    };
}

split_shells!(shared_interleaved, "shared-interleaved");
split_shells!(
    shared_rotated,
    "shared-rotated",
    repair_preserves_split_shell_face_order_in_3mf
);
split_shells!(
    six_rotated,
    "six-rotated",
    repair_preserves_split_shell_face_order_in_3mf
);
