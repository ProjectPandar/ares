use crate::Transform3d;

use super::block_inverse::block_inverse3;

pub(crate) type Matrix3 = [[f64; 3]; 3];

pub(crate) fn normal_matrix(transform: Transform3d) -> Matrix3 {
    block_inverse3(linear(transform)).transpose()
}

pub(crate) fn linear(transform: Transform3d) -> Matrix3 {
    let matrix = transform.as_matrix();
    std::array::from_fn(|row| std::array::from_fn(|column| matrix[row][column]))
}

pub(crate) fn inverse(transform: Transform3d) -> Transform3d {
    let matrix = transform.as_matrix();
    let inverse_linear = plane_inverse3(linear(transform));
    let offset = [matrix[0][3], matrix[1][3], matrix[2][3]];
    let translation = multiply_vector(inverse_linear, offset.map(|value| -value));
    let mut rows = [[0.; 4]; 4];
    for row in 0..3 {
        rows[row][..3].copy_from_slice(&inverse_linear[row]);
        rows[row][3] = translation[row];
    }
    rows[3][3] = 1.;
    Transform3d::from_rows(rows)
}

pub(crate) fn plane_inverse3(matrix: Matrix3) -> Matrix3 {
    // Eigen/src/LU/InverseImpl.h expands the first column and multiplies
    // the transposed cofactor matrix by a single reciprocal determinant.
    let [x, y, z] = std::array::from_fn(|row| matrix[row][0] * cofactor3(matrix, row, 0));
    let reciprocal = 1. / ((x + y) + z);
    std::array::from_fn(|row| {
        std::array::from_fn(|column| cofactor3(matrix, column, row) * reciprocal)
    })
}

fn cofactor3(matrix: Matrix3, row: usize, column: usize) -> f64 {
    let (r1, r2) = ((row + 1) % 3, (row + 2) % 3);
    let (c1, c2) = ((column + 1) % 3, (column + 2) % 3);
    matrix[r1][c1] * matrix[r2][c2] - matrix[r1][c2] * matrix[r2][c1]
}

fn multiply_vector(matrix: Matrix3, value: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|row| {
        let [x, y, z] = std::array::from_fn(|column| matrix[row][column] * value[column]);
        if row == 2 { x + (y + z) } else { (x + y) + z }
    })
}

pub(crate) trait Matrix3Ext {
    fn map_vector(self, value: [f64; 3]) -> [f64; 3];
    fn transpose(self) -> Self;
}

impl Matrix3Ext for Matrix3 {
    fn map_vector(self, value: [f64; 3]) -> [f64; 3] {
        multiply_vector(self, value)
    }
    fn transpose(self) -> Self {
        std::array::from_fn(|row| std::array::from_fn(|column| self[column][row]))
    }
}
