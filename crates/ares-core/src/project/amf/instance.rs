use crate::Transform3d;

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub(super) enum Field {
    DeltaX,
    DeltaY,
    DeltaZ,
    Rx,
    Ry,
    Rz,
    ScaleX,
    ScaleY,
    ScaleZ,
    MirrorX,
    MirrorY,
    MirrorZ,
}

#[derive(Clone, Copy)]
pub(super) struct Instance {
    values: [f32; 12],
    set: u16,
    pub(super) printable: bool,
}

impl Default for Instance {
    fn default() -> Self {
        Self {
            values: [0.0; 12],
            set: 0,
            printable: true,
        }
    }
}

impl Instance {
    pub(super) fn mark(&mut self, field: Field, value: f32) {
        let index = field as usize;
        self.values[index] = value;
        self.set |= 1 << index;
    }

    fn value(&self, field: Field) -> f64 {
        let index = field as usize;
        if self.set & (1 << index) != 0 {
            f64::from(self.values[index])
        } else if matches!(
            field,
            Field::ScaleX
                | Field::ScaleY
                | Field::ScaleZ
                | Field::MirrorX
                | Field::MirrorY
                | Field::MirrorZ
        ) {
            1.0
        } else {
            0.0
        }
    }

    pub(super) fn anything_set(&self) -> bool {
        self.set != 0
    }

    /// `ModelInstance` setters in `AMFParserContext::endDocument`: offset,
    /// rotation, scaling, mirror, then printable.
    pub(super) fn transform(&self) -> Transform3d {
        let (rx, ry, rz) = (
            self.value(Field::Rx) * 0.5,
            self.value(Field::Ry) * 0.5,
            self.value(Field::Rz) * 0.5,
        );
        let qx = Quat {
            x: rx.sin(),
            y: 0.0,
            z: 0.0,
            w: rx.cos(),
        };
        let qy = Quat {
            x: 0.0,
            y: ry.sin(),
            z: 0.0,
            w: ry.cos(),
        };
        let qz = Quat {
            x: 0.0,
            y: 0.0,
            z: rz.sin(),
            w: rz.cos(),
        };
        let r = qz.mul(qy).mul(qx).matrix();

        let raw_scale = [
            self.value(Field::ScaleX),
            self.value(Field::ScaleY),
            self.value(Field::ScaleZ),
        ];
        let mut mirror = [
            self.value(Field::MirrorX),
            self.value(Field::MirrorY),
            self.value(Field::MirrorZ),
        ];
        for value in &mut mirror {
            let abs = value.abs();
            if abs == 0.0 {
                *value = 1.0;
            } else if abs != 1.0 {
                *value /= abs;
            }
        }
        let mut scale = [0.0; 3];
        for axis in 0..3 {
            let current = raw_scale[axis];
            scale[axis] = if current * mirror[axis] < 0.0 {
                -current
            } else {
                current
            };
        }
        let (dx, dy, dz) = (
            self.value(Field::DeltaX),
            self.value(Field::DeltaY),
            self.value(Field::DeltaZ),
        );
        Transform3d::from_rows([
            [
                r[0][0] * scale[0],
                r[0][1] * scale[1],
                r[0][2] * scale[2],
                dx,
            ],
            [
                r[1][0] * scale[0],
                r[1][1] * scale[1],
                r[1][2] * scale[2],
                dy,
            ],
            [
                r[2][0] * scale[0],
                r[2][1] * scale[1],
                r[2][2] * scale[2],
                dz,
            ],
            [0.0, 0.0, 0.0, 1.0],
        ])
    }
}

#[derive(Clone, Copy)]
struct Quat {
    x: f64,
    y: f64,
    z: f64,
    w: f64,
}

impl Quat {
    fn mul(self, other: Self) -> Self {
        Self {
            x: self.w * other.x + self.x * other.w + self.y * other.z - self.z * other.y,
            y: self.w * other.y - self.x * other.z + self.y * other.w + self.z * other.x,
            z: self.w * other.z + self.x * other.y - self.y * other.x + self.z * other.w,
            w: self.w * other.w - self.x * other.x - self.y * other.y - self.z * other.z,
        }
    }

    fn matrix(self) -> [[f64; 3]; 3] {
        let (x, y, z, w) = (self.x, self.y, self.z, self.w);
        [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y - w * z),
                2.0 * (x * z + w * y),
            ],
            [
                2.0 * (x * y + w * z),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - w * x),
            ],
            [
                2.0 * (x * z - w * y),
                2.0 * (y * z + w * x),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ]
    }
}
