//! OrcaSlicer 2.5.0 `FillRectilinear.cpp:3418–3437` rounds the positioned
//! trapezoids before the centerline crop and multiline expansion.

use super::sparse_infill_smoothing::{compare_direct, compare_resaved};

macro_rules! witness {
    ($name:ident, $pattern:literal, $lines:literal, $factor:literal $(, $option:literal)*) => {
        mod $name {
            const FLAGS: &[&str] = &[
                "--sparse-infill-pattern", $pattern,
                "--fill-multiline", $lines,
                $($option,)*
                "--sparse-infill-smooth-factor", $factor,
            ];

            #[test]
            fn resaved() {
                super::compare_resaved("trapezoidal", stringify!($name), FLAGS);
            }

            #[test]
            fn direct() {
                super::compare_direct("trapezoidal", stringify!($name), FLAGS);
            }
        }
    };
}

witness!(grid, "grid", "2", "50%");
witness!(triangles, "triangles", "2", "50%");
witness!(tri_hexagon, "tri-hexagon", "2", "50%");
witness!(cubic, "cubic", "2", "50%");
witness!(maximum, "triangles", "2", "100%");
witness!(
    coarse_resolution,
    "tri-hexagon",
    "2",
    "50%",
    "--resolution",
    "0.04"
);
witness!(separated, "cubic", "3", "50%", "--separated-infills=1");
