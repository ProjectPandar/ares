use crate::{Point3d, SliceError};

use super::official_attributes::transform_from_3mf_specs_string;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform3d([[f64; 4]; 4]);

impl Transform3d {
    pub const IDENTITY: Self = Self([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]);

    pub fn parse_3mf(value: &str) -> Result<Self, SliceError> {
        Ok(transform_from_3mf_specs_string(value))
    }

    pub(super) fn parse_3mf_allow_nonfinite(value: &str) -> Result<Self, SliceError> {
        Ok(transform_from_3mf_specs_string(value))
    }

    pub(super) const fn from_3mf_values(values: [f64; 12]) -> Self {
        Self([
            [values[0], values[3], values[6], values[9]],
            [values[1], values[4], values[7], values[10]],
            [values[2], values[5], values[8], values[11]],
            [0.0, 0.0, 0.0, 1.0],
        ])
    }

    pub(crate) const fn from_rows(rows: [[f64; 4]; 4]) -> Self {
        Self(rows)
    }

    /// The matrix in column-major order (Eigen's storage and Three.js `Matrix4.fromArray`).
    pub fn to_column_major(self) -> [f64; 16] {
        std::array::from_fn(|index| self.0[index % 4][index / 4])
    }

    /// A transform from its column-major matrix (Three.js `Matrix4.toArray`).
    pub fn from_column_major(values: [f64; 16]) -> Self {
        Self([
            [values[0], values[4], values[8], values[12]],
            [values[1], values[5], values[9], values[13]],
            [values[2], values[6], values[10], values[14]],
            [values[3], values[7], values[11], values[15]],
        ])
    }

    pub(crate) fn parse_row_major(value: &str) -> Result<Self, SliceError> {
        let values = parse_values::<16>(value, "row-major transform", false)?;
        Ok(Self([
            [values[0], values[1], values[2], values[3]],
            [values[4], values[5], values[6], values[7]],
            [values[8], values[9], values[10], values[11]],
            [values[12], values[13], values[14], values[15]],
        ]))
    }

    pub(crate) const fn first_xy_column(self) -> (f64, f64) {
        (self.0[0][0], self.0[1][0])
    }

    pub(crate) fn linear_determinant(self) -> f64 {
        let [a, b, c, _] = self.0;
        a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0])
    }

    /// Determinant of Eigen's `Transform::rotation()` (`Transform.h:1052-1068`),
    /// extracted via `compute_rotation_scaling`.
    pub(crate) fn rotation_determinant(self) -> f64 {
        let linear = std::array::from_fn(|r| std::array::from_fn(|c| self.0[r][c]));
        let (rot, _) = crate::geometry::compute_rotation_scaling(linear);
        rot[0][0] * (rot[1][1] * rot[2][2] - rot[1][2] * rot[2][1])
            - rot[0][1] * (rot[1][0] * rot[2][2] - rot[1][2] * rot[2][0])
            + rot[0][2] * (rot[1][0] * rot[2][1] - rot[1][1] * rot[2][0])
    }

    pub(crate) fn transform_vector(self, v: [f64; 3]) -> [f64; 3] {
        [0, 1, 2].map(|row| self.0[row][0] * v[0] + self.0[row][1] * v[1] + self.0[row][2] * v[2])
    }

    pub(crate) fn try_inverse_affine(self) -> Option<Self> {
        let m = self.0;
        let cofactor = |i: usize, j: usize| {
            let (i1, i2) = ((i + 1) % 3, (i + 2) % 3);
            let (j1, j2) = ((j + 1) % 3, (j + 2) % 3);
            m[i1][j1] * m[i2][j2] - m[i1][j2] * m[i2][j1]
        };
        let det = cofactor(0, 0) * m[0][0] + cofactor(1, 0) * m[1][0] + cofactor(2, 0) * m[2][0];
        let invdet = 1.0 / det;
        if !invdet.is_finite() || !det.is_finite() {
            return None;
        }
        let mut rows = Self::IDENTITY.0;
        for (r, row) in rows[..3].iter_mut().enumerate() {
            let [x, y, z] = [0, 1, 2].map(|c| cofactor(c, r) * invdet);
            *row = [x, y, z, -(x * m[0][3] + y * m[1][3] + z * m[2][3])];
        }
        Some(Self(rows))
    }

    pub(crate) fn without_xy_translation(self) -> Self {
        let z_translation = self.0[2][3];
        let mut transform = self.without_translation();
        transform.0[2][3] = z_translation;
        transform
    }

    pub(crate) fn translation(self) -> [f64; 3] {
        [self.0[0][3], self.0[1][3], self.0[2][3]]
    }

    pub fn without_translation(self) -> Self {
        let mut transform = self;
        transform.0[0][3] = 0.0;
        transform.0[1][3] = 0.0;
        transform.0[2][3] = 0.0;
        transform
    }

    pub(crate) fn translated(self, translation: Point3d) -> Self {
        let translation = [translation.x, translation.y, translation.z];
        let local = [0, 1, 2].map(|row| {
            (0..3)
                .map(|column| self.0[row][column] * translation[column])
                .sum()
        });
        self.pretranslated(Point3d::new(local[0], local[1], local[2]))
    }

    pub(crate) fn pretranslated(self, translation: Point3d) -> Self {
        let mut transform = self;
        transform.0[0][3] += translation.x;
        transform.0[1][3] += translation.y;
        transform.0[2][3] += translation.z;
        transform
    }

    pub(crate) fn with_translation(self, translation: Point3d) -> Self {
        let mut transform = self;
        transform.0[0][3] = translation.x;
        transform.0[1][3] = translation.y;
        transform.0[2][3] = translation.z;
        transform
    }

    /// Post-multiplies the linear part by diag(x, y, 1) (`GLGizmoSVG::draw_size`).
    pub(crate) fn post_scaled_xy(self, x: f64, y: f64) -> Self {
        let mut transform = self;
        for row in &mut transform.0[..3] {
            row[0] *= x;
            row[1] *= y;
        }
        transform
    }

    /// Post-multiplies the linear part by a mirror on local X and/or Y (`GLGizmoSVG::draw_mirroring`).
    pub(crate) fn post_mirrored(self, mirror_x: bool, mirror_y: bool) -> Self {
        self.post_scaled_xy(
            if mirror_x { -1.0 } else { 1.0 },
            if mirror_y { -1.0 } else { 1.0 },
        )
    }

    pub(crate) fn prescaled_xy(self, factor: f64) -> Self {
        let mut transform = self;
        let reciprocal = 1.0 / factor;
        for row in &mut transform.0[..2] {
            for coefficient in row {
                *coefficient *= reciprocal;
            }
        }
        transform
    }

    pub(crate) fn with_shrinkage_compensation(self, (xy, z): (f64, f64)) -> Self {
        let mut transform = self;
        for row in &mut transform.0[..2] {
            for coefficient in &mut row[..3] {
                *coefficient *= xy;
            }
        }
        transform.with_z_shrinkage_compensation(z)
    }

    pub(crate) fn with_z_shrinkage_compensation(self, factor: f64) -> Self {
        let mut transform = self;
        for coefficient in &mut transform.0[2] {
            *coefficient *= factor;
        }
        transform
    }

    pub(crate) fn fixed_order_less_than(self, rhs: Self) -> bool {
        for index in 0..16 {
            let row = index % 4;
            let column = index / 4;
            if self.0[row][column] < rhs.0[row][column] {
                return true;
            }
            if self.0[row][column] > rhs.0[row][column] {
                return false;
            }
        }
        false
    }

    pub(crate) fn fixed_order_equal(self, rhs: Self) -> bool {
        for index in 0..16 {
            let row = index % 4;
            let column = index / 4;
            if self.0[row][column] != rhs.0[row][column] {
                return false;
            }
        }
        true
    }

    /// Zero the X/Y translation, mirroring upstream
    /// `get_matrix_no_offset().pretranslate(...)` composition
    /// (`Brim.cpp:371-374`).
    pub(crate) fn clear_translation_xy(&mut self) {
        self.0[0][3] = 0.0;
        self.0[1][3] = 0.0;
    }

    pub(crate) fn transform_z_f32(self, point: Point3d) -> f32 {
        self.0[2][0] as f32 * point.x as f32
            + self.0[2][1] as f32 * point.y as f32
            + self.0[2][2] as f32 * point.z as f32
            + self.0[2][3] as f32
    }

    pub(crate) fn transform_point_f32(self, point: Point3d) -> [f32; 3] {
        // Eigen's slicing affine path rounds each X/Y/Z product and sum separately.
        // Explicit FMA changes scaled mesh vertices and bridge paths (ARD-0076).
        let point = [point.x as f32, point.y as f32, point.z as f32];
        [0, 1, 2].map(|row| {
            let coefficients = self.0[row].map(|c| c as f32);
            let linear = coefficients[0] * point[0]
                + coefficients[1] * point[1]
                + coefficients[2] * point[2];
            linear + coefficients[3]
        })
    }

    fn row_sum(row: usize, first: f64, second: f64, third: f64) -> f64 {
        if row < 2 {
            (first + second) + third
        } else {
            first + (second + third)
        }
    }

    pub fn then(self, rhs: Self) -> Self {
        let mut product = Self::IDENTITY.0;
        for (row, product_row) in product.iter_mut().enumerate().take(3) {
            for (column, value) in product_row.iter_mut().enumerate().take(3) {
                *value = Self::row_sum(
                    row,
                    self.0[row][0] * rhs.0[0][column],
                    self.0[row][1] * rhs.0[1][column],
                    self.0[row][2] * rhs.0[2][column],
                );
            }
            let translation = Self::row_sum(
                row,
                self.0[row][0] * rhs.0[0][3],
                self.0[row][1] * rhs.0[1][3],
                self.0[row][2] * rhs.0[2][3],
            );
            product_row[3] = translation + self.0[row][3];
        }
        Self(product)
    }

    /// The raw row-major matrix (used by the exclude-object hull port,
    /// `Model.cpp:2625-2644`).
    pub(crate) fn as_matrix(&self) -> &[[f64; 4]; 4] {
        &self.0
    }

    pub fn transform_point(self, point: Point3d) -> Point3d {
        Point3d {
            x: self.0[0][0] * point.x
                + self.0[0][1] * point.y
                + self.0[0][2] * point.z
                + self.0[0][3],
            y: self.0[1][0] * point.x
                + self.0[1][1] * point.y
                + self.0[1][2] * point.z
                + self.0[1][3],
            z: self.0[2][0] * point.x
                + self.0[2][1] * point.y
                + self.0[2][2] * point.z
                + self.0[2][3],
        }
    }
}

const _: fn(Transform3d, Point3d) -> Transform3d = Transform3d::translated;
const _: fn(Transform3d, Point3d) -> [f32; 3] = Transform3d::transform_point_f32;

impl Default for Transform3d {
    fn default() -> Self {
        Self::IDENTITY
    }
}

fn parse_values<const N: usize>(
    value: &str,
    name: &str,
    require_finite: bool,
) -> Result<[f64; N], SliceError> {
    let tokens = value.split_ascii_whitespace().collect::<Vec<_>>();
    if tokens.len() != N {
        return Err(SliceError::InvalidInput(format!(
            "invalid {name}: expected {N} numbers, found {}",
            tokens.len()
        )));
    }
    let mut values = [0.0; N];
    for (output, token) in values.iter_mut().zip(tokens) {
        *output = token.parse::<f64>().map_err(|_| {
            SliceError::InvalidInput(format!("invalid {name}: {token:?} is not a number"))
        })?;
        if require_finite && !output.is_finite() {
            return Err(SliceError::InvalidInput(format!(
                "invalid {name}: values must be finite"
            )));
        }
    }
    Ok(values)
}
