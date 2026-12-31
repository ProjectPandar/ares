//! Affine transform used by the texture displacement frame code.

/// Row-major 4x4 affine matrix, matching Eigen's `Transform3d` values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform3d {
    pub matrix: [[f64; 4]; 4],
}

impl Default for Transform3d {
    fn default() -> Self {
        Self::identity()
    }
}

impl Transform3d {
    pub fn identity() -> Self {
        Self {
            matrix: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    pub fn from_matrix(matrix: [[f64; 4]; 4]) -> Self {
        Self { matrix }
    }

    pub fn multiply(&self, other: &Self) -> Self {
        let mut matrix = [[0.0f64; 4]; 4];
        for (r, row) in matrix.iter_mut().enumerate() {
            for (c, slot) in row.iter_mut().enumerate() {
                let column = [
                    other.matrix[0][c],
                    other.matrix[1][c],
                    other.matrix[2][c],
                    other.matrix[3][c],
                ];
                *slot = dot4(&self.matrix[r], &column);
            }
        }
        Self { matrix }
    }

    pub fn translation(&self) -> [f64; 3] {
        [self.matrix[0][3], self.matrix[1][3], self.matrix[2][3]]
    }

    pub fn apply_point(&self, point: [f64; 3]) -> [f64; 3] {
        let m = &self.matrix;
        [
            (m[0][0] * point[0] + m[0][1] * point[1]) + (m[0][2] * point[2] + m[0][3]),
            (m[1][0] * point[0] + m[1][1] * point[1]) + (m[1][2] * point[2] + m[1][3]),
            (m[2][0] * point[0] + m[2][1] * point[1]) + (m[2][2] * point[2] + m[2][3]),
        ]
    }

    pub fn determinant_linear(&self) -> f64 {
        let m = &self.matrix;
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    }

    pub fn approx_identity(&self) -> bool {
        for (index, &value) in self.matrix.iter().flatten().enumerate() {
            let expected = f64::from(u8::from(index / 4 == index % 4));
            if (value - expected).abs() > 1e-12 {
                return false;
            }
        }
        true
    }

    pub fn inverse(&self) -> Self {
        let mut a = [[0.0f64; 8]; 4];
        for (r, row) in a.iter_mut().enumerate() {
            for (c, slot) in row.iter_mut().take(4).enumerate() {
                *slot = self.matrix[r][c];
            }
            row[r + 4] = 1.0;
        }
        for col in 0..4 {
            let pivot = pivot_row(&a, col);
            a.swap(col, pivot);
            let div = a[col][col];
            for x in &mut a[col] {
                *x /= div;
            }
            for r in 0..4 {
                eliminate_row(&mut a, col, r);
            }
        }
        let mut matrix = [[0.0f64; 4]; 4];
        for (row, dst) in a.iter().zip(matrix.iter_mut()) {
            dst.copy_from_slice(&row[4..8]);
        }
        Self { matrix }
    }
}

#[inline]
fn dot4(a: &[f64; 4], b: &[f64; 4]) -> f64 {
    (a[0] * b[0] + a[1] * b[1]) + (a[2] * b[2] + a[3] * b[3])
}

fn pivot_row(a: &[[f64; 8]; 4], col: usize) -> usize {
    let mut pivot = col;
    for r in col + 1..4 {
        if a[r][col].abs() > a[pivot][col].abs() {
            pivot = r;
        }
    }
    pivot
}

fn eliminate_row(a: &mut [[f64; 8]; 4], col: usize, r: usize) {
    if r == col {
        return;
    }
    let factor = a[r][col];
    let pivot = a[col];
    for c in 0..8 {
        a[r][c] -= factor * pivot[c];
    }
}
