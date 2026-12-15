//! OrcaSlicer 2.5.0 `FillCrossHatch.cpp:211–222` rounds translated
//! transition lines before multiline expansion and clipping.

use super::sparse_infill_smoothing::{compare_direct, compare_resaved};

macro_rules! witness {
    ($name:ident, $factor:literal $(, $option:literal)*) => {
        mod $name {
            const FLAGS: &[&str] = &[$($option,)* "--sparse-infill-smooth-factor", $factor];

            #[test]
            fn resaved() {
                super::compare_resaved("crosshatch", stringify!($name), FLAGS);
            }

            #[test]
            fn direct() {
                super::compare_direct("crosshatch", stringify!($name), FLAGS);
            }
        }
    };
}

witness!(low, "10%");
witness!(half, "50%");
witness!(maximum, "100%");
witness!(multiline, "50%", "--fill-multiline", "2");
witness!(coarse_resolution, "50%", "--resolution", "0.04");
witness!(
    separated_multiline,
    "50%",
    "--separated-infills=1",
    "--fill-multiline",
    "2"
);
