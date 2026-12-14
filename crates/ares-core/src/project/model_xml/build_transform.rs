//! bbs_3mf.cpp:4464-4472 (`_apply_transform`): build-item matrices.

use crate::SliceError;

use super::super::transform::Transform3d;

pub(in crate::project) trait BuildTransform: Default {
    fn parse(value: &str) -> Result<Self, SliceError>;
}

impl BuildTransform for Transform3d {
    fn parse(value: &str) -> Result<Self, SliceError> {
        let transform = Self::parse_3mf_allow_nonfinite(value)?;
        // bbs_3mf.cpp:4464-4472 (_apply_transform) leaves the instance at
        // identity unless the matrix is finite and its linear part invertible.
        if transform
            .as_matrix()
            .iter()
            .flatten()
            .all(|x| x.is_finite())
            && full_linear_rank(transform)
        {
            Ok(transform)
        } else {
            Ok(Self::IDENTITY)
        }
    }
}

fn full_linear_rank(transform: Transform3d) -> bool {
    let mut lu = std::array::from_fn::<_, 3, _>(|row| {
        let [x, y, z, _] = transform.as_matrix()[row];
        [x, y, z]
    });
    let mut pivots = [0.0; 3];
    for (k, pivot) in pivots.iter_mut().enumerate() {
        let (best_row, best_col, score) = largest_pivot(&lu, k);
        *pivot = score;
        if *pivot == 0.0 {
            return false;
        }
        lu.swap(k, best_row);
        for row in &mut lu {
            row.swap(k, best_col);
        }
        let pivot_row = lu[k];
        for row in lu.iter_mut().skip(k + 1) {
            let ratio = row[k] / pivot_row[k];
            for (value, coefficient) in row.iter_mut().zip(pivot_row).skip(k + 1) {
                *value -= ratio * coefficient;
            }
        }
    }
    // FullPivLU::rank compares each pivot to the maximum times diagonalSize * epsilon.
    let threshold = pivots.into_iter().fold(0.0, f64::max) * (3.0 * f64::EPSILON);
    pivots.into_iter().all(|pivot| pivot > threshold)
}

fn largest_pivot(lu: &[[f64; 3]; 3], start: usize) -> (usize, usize, f64) {
    let mut best = (start, start, lu[start][start].abs());
    // Eigen FullPivLU chooses the largest remaining coefficient in column order.
    for col in start..3 {
        for (row, values) in lu.iter().enumerate().skip(start) {
            let score = values[col].abs();
            if score > best.2 {
                best = (row, col, score);
            }
        }
    }
    best
}
