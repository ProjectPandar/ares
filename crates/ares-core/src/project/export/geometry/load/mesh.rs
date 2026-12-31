use super::*;

impl Mesh {
    pub(super) fn center(&mut self) -> Result<[f64; 3], SliceError> {
        let Some(&first) = self.vertices.first() else {
            return Err(invalid("empty mesh"));
        };
        if self.triangles.is_empty() {
            return Err(invalid("empty mesh"));
        }
        let mut offset = [0.0; 3];
        for (axis, offset) in offset.iter_mut().enumerate() {
            let (min, max) = self
                .vertices
                .iter()
                .fold((first[axis], first[axis]), |(min, max), p| {
                    (min.min(p[axis]), max.max(p[axis]))
                });
            let center = (f64::from(min) + f64::from(max)) * 0.5;
            let shift = center as f32;
            for vertex in &mut self.vertices {
                vertex[axis] -= shift;
            }
            *offset = center;
        }
        Ok(offset)
    }
}
