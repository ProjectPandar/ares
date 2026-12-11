//! Inverse through Eigen's general path for a runtime-sized block
//! (`Eigen/src/LU/InverseImpl.h:26-29`): partial-pivot LU
//! (`Eigen/src/LU/PartialPivLU.h`, `unblocked_lu`) and the triangular
//! solves of `PartialPivLU::_solve_impl`, in Eigen's operation order.

use super::Matrix3;

/// Inverse of `matrix` via the LU path upstream's
/// `matrix().block(0, 0, 3, 3).inverse()` takes (`LayOnFace.cpp:93,219`).
pub(super) fn block_inverse3(matrix: Matrix3) -> Matrix3 {
    let mut lu = matrix;
    let mut piv = [0usize; 3];
    for (k, pivot_slot) in piv.iter_mut().enumerate() {
        let pivot = pivot_row(&lu, k);
        *pivot_slot = pivot;
        if lu[pivot][k] != 0.0 {
            if pivot != k {
                lu.swap(k, pivot);
            }
            let divisor = lu[k][k];
            for row in lu.iter_mut().skip(k + 1) {
                row[k] /= divisor;
            }
            rank1_update(&mut lu, k);
        }
    }
    let mut x: Matrix3 = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    for (k, &pivot) in piv.iter().enumerate() {
        if pivot != k {
            x.swap(k, pivot);
        }
    }
    forward_solve(&lu, &mut x);
    back_solve(&lu, &mut x);
    x
}

/// First row at or below the diagonal holding the largest absolute entry
/// in column `k`, as in `maxCoeff`.
fn pivot_row(lu: &Matrix3, k: usize) -> usize {
    lu.iter()
        .skip(k)
        .enumerate()
        .fold(k, |best, (offset, row)| {
            if row[k].abs() > lu[best][k].abs() {
                k + offset
            } else {
                best
            }
        })
}

/// `lu.bottomRightCorner(..) -= lu.col(k).tail(..) * lu.row(k).tail(..)`.
fn rank1_update(lu: &mut Matrix3, k: usize) {
    let pivot_row = lu[k];
    for row in lu.iter_mut().skip(k + 1) {
        let factor = row[k];
        for (entry, &pivot_entry) in row.iter_mut().skip(k + 1).zip(pivot_row.iter().skip(k + 1)) {
            *entry -= factor * pivot_entry;
        }
    }
}

/// Unit-lower solve in place: rows below each finalized row absorb its
/// contribution (Eigen's ColMajor triangular kernel order).
fn forward_solve(lu: &Matrix3, x: &mut Matrix3) {
    for k in 0..3 {
        let source = x[k];
        for (row, lu_row) in x.iter_mut().skip(k + 1).zip(lu.iter().skip(k + 1)) {
            let factor = lu_row[k];
            for (entry, &value) in row.iter_mut().zip(source.iter()) {
                *entry -= factor * value;
            }
        }
    }
}

/// Upper solve in place: each row is scaled by the reciprocal diagonal
/// before its finalized values propagate upward (`otherij *= 1/U(i,i)`,
/// then `r(i3) -= b * l(i3)` in Eigen's ColMajor triangular kernel).
fn back_solve(lu: &Matrix3, x: &mut Matrix3) {
    for k in (0..3).rev() {
        let reciprocal = 1.0 / lu[k][k];
        for entry in x[k].iter_mut() {
            *entry *= reciprocal;
        }
        let source = x[k];
        for (row, lu_row) in x.iter_mut().take(k).zip(lu.iter().take(k)) {
            let factor = lu_row[k];
            for (entry, &value) in row.iter_mut().zip(source.iter()) {
                *entry -= factor * value;
            }
        }
    }
}
