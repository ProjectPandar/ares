use super::super::plate_list::{BoundingBox, InstanceKey, PlateModel};
use super::keys;
use crate::{Project, Transform3d};

pub(crate) struct Model<'a>(pub(crate) &'a mut Project);

impl PlateModel for Model<'_> {
    fn keys(&self) -> Vec<InstanceKey> {
        keys(self.0)
    }
    fn convex_hull_bounding_box(&self, key: InstanceKey) -> BoundingBox {
        super::super::selection::instance_bounding_box(self.0, key)
    }
    fn valid_instance(&self, key: InstanceKey) -> bool {
        self.0
            .objects()
            .get(key.0)
            .is_some_and(|object| key.1 < object.instances().len())
    }
    fn translate(&mut self, key: InstanceKey, offset: [f64; 2]) {
        let mut rows = *self.0.objects()[key.0].instances()[key.1]
            .transform()
            .as_matrix();
        rows[0][3] += offset[0];
        rows[1][3] += offset[1];
        self.0
            .set_instance_transform(key.0, key.1, Transform3d::from_rows(rows));
    }
}
