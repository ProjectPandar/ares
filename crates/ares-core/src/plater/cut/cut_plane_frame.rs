//! Cut plane frame (`GLGizmoCut3D::m_cut_matrix` and cut placement).
use super::plane::CutFrame;
use crate::SliceError;
use crate::project::{Point3d, Transform3d};

pub(crate) struct CutPlane {
    pub(super) center: Option<[f64; 2]>,
    pub(super) z: f64,
    pub(super) rotation: Transform3d,
    pub(super) inverse: Transform3d,
}

impl CutPlane {
    pub(super) fn horizontal(z: f64) -> Self {
        Self {
            center: None,
            z,
            rotation: Transform3d::IDENTITY,
            inverse: Transform3d::IDENTITY,
        }
    }

    pub(super) fn from_frame(frame: CutFrame) -> Result<Self, SliceError> {
        let [x, y, z] = frame.center;
        let rotation = frame_rotation(frame.rotation, false);
        let inverse = frame_rotation(frame.rotation, true);
        let orthonormal = inverse
            .then(rotation)
            .to_column_major()
            .into_iter()
            .zip(Transform3d::IDENTITY.to_column_major())
            .all(|(actual, expected)| (actual - expected).abs() <= 1e-9);
        if !orthonormal || rotation.linear_determinant() <= 0.0 {
            return Err(SliceError::InvalidInput(
                "the cut plane rotation must be a proper orthonormal frame".into(),
            ));
        }
        Ok(Self {
            center: Some([x, y]),
            z,
            rotation,
            inverse,
        })
    }

    pub(super) fn with_connector_centers(
        frame: CutFrame,
        centers: impl IntoIterator<Item = [f64; 3]>,
        kind: &str,
    ) -> Result<Self, SliceError> {
        let plane = Self::from_frame(frame)?;
        let normal = plane.rotation.transform_point(Point3d::new(0.0, 0.0, 1.0));
        let [cx, cy, cz] = frame.center;
        for [x, y, z] in centers {
            let distance = normal.x * (x - cx) + normal.y * (y - cy) + normal.z * (z - cz);
            if !distance.is_finite() || distance.abs() > 1e-9 {
                return Err(SliceError::InvalidInput(format!(
                    "the {kind} center must lie on the cut plane"
                )));
            }
        }
        Ok(plane)
    }

    pub(crate) fn in_instance_frame(&self, offset: Point3d) -> (Transform3d, Transform3d) {
        let [x, y] = self
            .center
            .map_or([0.0; 2], |[x, y]| [x - offset.x, y - offset.y]);
        let z = self.z - offset.z;
        (
            self.rotation.pretranslated(Point3d::new(x, y, z)),
            self.inverse.translated(Point3d::new(-x, -y, -z)),
        )
    }

    pub(crate) fn normal(&self) -> Point3d {
        self.rotation.transform_point(Point3d::new(0.0, 0.0, 1.0))
    }

    pub(crate) fn center(&self) -> Point3d {
        let [x, y] = self.center.unwrap_or_default();
        Point3d::new(x, y, self.z)
    }

    pub(crate) fn has_frame(&self) -> bool {
        self.center.is_some()
    }

    pub(crate) fn placement(&self, side: usize, choice: CutPlacementChoice) -> Transform3d {
        let (sin, cos) = std::f64::consts::PI.sin_cos();
        let flip = Transform3d::from_rows([
            [1.0, 0.0, 0.0, 0.0],
            [0.0, cos, -sin, 0.0],
            [0.0, sin, cos, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]);
        match choice {
            CutPlacementChoice::KeepOrientation => Transform3d::IDENTITY,
            CutPlacementChoice::Flip => flip,
            CutPlacementChoice::PlaceOnCut if side == 0 => self.inverse,
            CutPlacementChoice::PlaceOnCut => flip.then(self.inverse),
        }
    }
}

fn frame_rotation(rotation: [f64; 9], transpose: bool) -> Transform3d {
    let (row_stride, col_stride) = if transpose { (3, 1) } else { (1, 3) };
    let row = |i: usize| {
        let start = i * row_stride;
        [
            rotation[start],
            rotation[start + col_stride],
            rotation[start + 2 * col_stride],
            0.0,
        ]
    };
    Transform3d::from_rows([row(0), row(1), row(2), [0.0, 0.0, 0.0, 1.0]])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CutPlacementChoice {
    KeepOrientation,
    PlaceOnCut,
    Flip,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CutPlacement {
    pub upper: CutPlacementChoice,
    pub lower: CutPlacementChoice,
}

impl Default for CutPlacement {
    fn default() -> Self {
        Self {
            upper: CutPlacementChoice::PlaceOnCut,
            lower: CutPlacementChoice::KeepOrientation,
        }
    }
}
