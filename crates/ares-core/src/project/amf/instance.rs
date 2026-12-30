use crate::{Transform3d, plater::transformation};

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

    /// `ModelInstance` setters in `AMFParserContext::endDocument`:
    /// offset, rotation, scaling, then mirror.
    pub(super) fn transform(&self) -> Transform3d {
        let offset = [
            self.value(Field::DeltaX),
            self.value(Field::DeltaY),
            self.value(Field::DeltaZ),
        ];
        let rotation = [
            self.value(Field::Rx),
            self.value(Field::Ry),
            self.value(Field::Rz),
        ];
        let scale = [
            self.value(Field::ScaleX),
            self.value(Field::ScaleY),
            self.value(Field::ScaleZ),
        ];
        let mirror = [
            self.value(Field::MirrorX),
            self.value(Field::MirrorY),
            self.value(Field::MirrorZ),
        ];
        let mut transform = transformation::with_offset(Transform3d::IDENTITY, offset);
        transform = transformation::with_rotation(transform, rotation);
        transform = transformation::with_scaling_factor(transform, scale);
        transformation::with_mirror(transform, mirror)
    }
}
