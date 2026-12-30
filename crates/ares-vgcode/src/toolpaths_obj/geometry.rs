//! Segment axis, corner and cross-section geometry (`GCodeViewer.cpp:2863-2955`).

#[derive(Copy, Clone)]
pub(super) struct V3 {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) z: f32,
}

impl From<[f32; 3]> for V3 {
    fn from(value: [f32; 3]) -> Self {
        Self {
            x: value[0],
            y: value[1],
            z: value[2],
        }
    }
}

impl V3 {
    const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    const Z: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 1.0,
    };

    pub(super) fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
            z: self.z + other.z,
        }
    }

    pub(super) fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }

    pub(super) fn scale(self, factor: f32) -> Self {
        Self {
            x: self.x * factor,
            y: self.y * factor,
            z: self.z * factor,
        }
    }

    pub(super) fn neg(self) -> Self {
        Self {
            x: -self.x,
            y: -self.y,
            z: -self.z,
        }
    }

    pub(super) fn dot(self, other: Self) -> f32 {
        self.x * other.x + (self.y * other.y + self.z * other.z)
    }

    pub(super) fn cross(self, other: Self) -> Self {
        Self {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }

    pub(super) fn normalized(self) -> Self {
        let squared = self.dot(self);
        if squared == 0.0 {
            return Self::ZERO;
        }
        let norm = squared.sqrt();
        Self {
            x: self.x / norm,
            y: self.y / norm,
            z: self.z / norm,
        }
    }
}

#[derive(Copy, Clone)]
pub(super) struct Axes {
    pub(super) forward: V3,
    pub(super) right: V3,
    pub(super) up: V3,
}

pub(super) fn local_axes(v1: V3, v2: V3) -> Axes {
    let forward = v2.sub(v1).normalized();
    let right = forward.cross(V3::Z).normalized();
    let up = right.cross(forward);
    Axes { forward, right, up }
}

#[derive(Copy, Clone)]
pub(super) struct Vertex {
    pub(super) position: V3,
    pub(super) normal: V3,
}

#[derive(Copy, Clone)]
pub(super) struct CrossSection {
    pub(super) right: Vertex,
    pub(super) top: Vertex,
    pub(super) left: Vertex,
    pub(super) bottom: Vertex,
}

pub(super) fn cross_section(v: V3, right: V3, up: V3, width: f32, height: f32) -> CrossSection {
    let w_shift = right.scale(0.5 * width);
    let h_shift = up.scale(0.5 * height);
    CrossSection {
        right: Vertex {
            position: v.add(w_shift),
            normal: right,
        },
        top: Vertex {
            position: v.add(h_shift),
            normal: up,
        },
        left: Vertex {
            position: v.sub(w_shift),
            normal: right.neg(),
        },
        bottom: Vertex {
            position: v.sub(h_shift),
            normal: up.neg(),
        },
    }
}

pub(super) enum Corner {
    RightTurn,
    LeftTurn,
    Straight,
}

pub(super) fn corner_cross_section(
    v: V3,
    axes1: Axes,
    axes2: Axes,
    width: f32,
    height: f32,
) -> (CrossSection, Corner) {
    let corner = if ((axes1.forward.dot(axes2.forward).abs() - 1.0).abs() as f64) < 1e-4 {
        Corner::Straight
    } else if axes1.up.dot(axes1.forward.cross(axes2.forward)) < 0.0 {
        Corner::RightTurn
    } else {
        Corner::LeftTurn
    };
    let right = axes1.right.add(axes2.right).scale(0.5).normalized();
    (cross_section(v, right, axes1.up, width, height), corner)
}
