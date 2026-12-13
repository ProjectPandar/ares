use super::{Mesh, Transform3d};
use crate::{Point3d, SliceError, project::model_xml::BuildTransform};

#[derive(Debug, Default, PartialEq)]
pub(super) struct PlainBuildTransform(Transform3d);

impl BuildTransform for PlainBuildTransform {
    fn parse(value: &str) -> Result<Self, SliceError> {
        let transform = Transform3d::parse_3mf_allow_nonfinite(value)?;
        // bbs_3mf.cpp:4464–4472 leaves the instance at identity when this check fails.
        if transform
            .as_matrix()
            .iter()
            .flatten()
            .all(|x| x.is_finite())
            && full_linear_rank(transform)
        {
            Ok(Self(transform))
        } else {
            Ok(Self::default())
        }
    }
}

impl PlainBuildTransform {
    pub(super) fn place(&self, mesh: &Mesh, ground: bool) -> Transform3d {
        // bbs_3mf.cpp:2337–2358 transfers the centered volume offset to the instance.
        let [x, y, z] = mesh.source_offset;
        let instance = self.0.translated(Point3d::new(x, y, z));
        if !ground {
            return instance;
        }
        let [a, b, c, shift] = instance.as_matrix()[2];
        // Model.cpp:1644–1672 scans the transformed vertex Z coordinates before adding the offset.
        let min_z = mesh
            .vertices
            .iter()
            .map(|p| {
                let [x, y, z] = p.map(f64::from);
                a * x + b * y + c * z
            })
            .fold(f64::INFINITY, f64::min)
            + shift;
        if min_z == 0.0 {
            instance
        } else {
            instance.pretranslated(Point3d::new(0.0, 0.0, -min_z))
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
