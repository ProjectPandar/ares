//! Moving the prime tower with the mouse. Positions are scene coordinates and `bounds` is the
//! tower's box with its brim, both as in `PrimeTowerPreview`; the original leaves the rotation
//! out of the box (`GLVolume::bounding_box`, `3DScene.hpp:267`).

use super::PlaterSession;
use super::arrange_job::set_at;

impl PlaterSession {
    /// Where the plate's tower stops when it is dragged to `position`.
    pub fn clamp_prime_tower(
        &self,
        plate: usize,
        bounds: [[f64; 2]; 2],
        position: [f64; 2],
    ) -> [f64; 2] {
        let printer = &self.project.settings().printer.remaining;
        let areas = (
            printer.extruder_printable_area.0.as_slice(),
            printer.printable_area.0.as_slice(),
        );
        self.plates.clamp_tower(plate, areas, bounds, position)
    }

    /// The end of the drag (`GLCanvas3D::do_move`, `GLCanvas3D.cpp:5875-5893`): the plate's
    /// `wipe_tower_x`/`wipe_tower_y`.
    pub fn move_prime_tower(&mut self, plate: usize, bounds: [[f64; 2]; 2], position: [f64; 2]) {
        let [x, y] = self.clamp_prime_tower(plate, bounds, position);
        let origin = self.plates.plate_origin(plate);
        let mut positions = self.tower_positions();
        set_at(&mut positions.0, plate, x - origin[0]);
        set_at(&mut positions.1, plate, y - origin[1]);
        self.wipe_tower = Some(positions);
    }
}
