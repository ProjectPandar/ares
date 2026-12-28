use super::Towers;
use crate::SliceError;
use crate::plater::selection::instance_bounding_box;
use crate::project_slice::gcode_emit::wipe_tower_estimate::{
    Footprint, estimate_footprint, resolve_wipe_tower_type,
};

impl Towers<'_> {
    /// `estimate_wipe_tower_footprint(config, plate_extruder_size, use_global_objects)` of the
    /// plate at `index`.
    pub(in crate::plater) fn footprint(
        &self,
        index: usize,
        plate_extruder_size: usize,
        use_global_objects: bool,
    ) -> Result<Footprint, SliceError> {
        let (plates, project, config) = (self.plates, self.project, self.config);
        let inputs = (project, config, self.zones);
        let mut extruders = if self.cli {
            plates.plate_extruders_cli(index, (project, config), true)?
        } else {
            plates.plate_extruders(index, inputs, true)?
        };
        let mut id = 1;
        while extruders.len() < plate_extruder_size {
            if !extruders.contains(&id) {
                extruders.push(id);
            }
            id += 1;
        }
        self.footprint_for_extruders(index, extruders, use_global_objects)
    }

    /// Fresh CLI models have no plate instances before arrange (`OrcaSlicer.cpp:5729-5812`);
    /// only the explicit used count fills the extruder list.
    pub(in crate::plater) fn footprint_from_count(
        &self,
        index: usize,
        plate_extruder_size: usize,
        use_global_objects: bool,
    ) -> Result<Footprint, SliceError> {
        let extruders = (1..=plate_extruder_size as i32).collect();
        self.footprint_for_extruders(index, extruders, use_global_objects)
    }

    pub(in crate::plater) fn footprint_for_extruders(
        &self,
        index: usize,
        mut extruders: Vec<i32>,
        use_global_objects: bool,
    ) -> Result<Footprint, SliceError> {
        let (project, config) = (self.project, self.config);
        let tower_filament = config.option("wipe_tower_filament").int() as i32;
        if config.option("enable_prime_tower").bool()
            && extruders.len() > 1
            && tower_filament > 0
            && !extruders.contains(&tower_filament)
        {
            extruders.push(tower_filament);
        }
        if extruders.is_empty() {
            return Ok(Footprint::default());
        }
        let global_layer_height = config.option("layer_height").float();
        let (mut max_height, mut layer_height) = (0.0_f64, f64::MAX);
        for (object_index, object) in project.objects().iter().enumerate() {
            if !self.includes_object(index, object_index, use_global_objects)? {
                continue;
            }
            max_height =
                max_height.max(self.counted_height(index, object_index, use_global_objects)?);
            let own = object
                .object_overrides()
                .layer_height
                .map(|height| height.0);
            layer_height = layer_height.min(own.unwrap_or(global_layer_height));
        }
        if layer_height == f64::MAX {
            layer_height = global_layer_height;
        }
        let filament_ids: Vec<u32> = extruders
            .iter()
            .filter(|&&id| id > 0)
            .map(|&id| (id - 1) as u32)
            .collect();
        let is_bbl = crate::print::validate::project_is_bbl(
            self.project.settings(),
            &self.project.documents().project_settings_raw,
            None,
        )?;
        Ok(estimate_footprint(
            config,
            resolve_wipe_tower_type(config, is_bbl),
            &filament_ids,
            layer_height,
            max_height,
        ))
    }

    fn includes_object(
        &self,
        index: usize,
        object_index: usize,
        use_global_objects: bool,
    ) -> Result<bool, SliceError> {
        if use_global_objects {
            return Ok(true);
        }
        if self.cli {
            return self.plates.contains_any_totally_cli(
                index,
                object_index,
                self.project,
                self.config,
            );
        }
        self.plates.contains_any_totally(
            index,
            object_index,
            (self.project, self.config, self.zones),
        )
    }

    /// The tallest instance of the object the footprint counts (`instance_convex_hull_bounding_box`
    /// per instance, `:4011-4016`).
    fn counted_height(
        &self,
        index: usize,
        object_index: usize,
        use_global_objects: bool,
    ) -> Result<f64, SliceError> {
        let mut height = 0.0_f64;
        for instance in 0..self.project.objects()[object_index].instances().len() {
            let key = (object_index, instance);
            let included = if use_global_objects {
                true
            } else if self.cli {
                self.plates
                    .contains_totally_cli(index, key, self.project, self.config)?
            } else {
                self.plates
                    .contains_totally(index, key, (self.project, self.config, self.zones))?
            };
            if included {
                let (min, max) = instance_bounding_box(self.project, key);
                height = height.max(max[2] - min[2]);
            }
        }
        Ok(height)
    }
}
