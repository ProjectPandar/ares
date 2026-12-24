//! `WipeTower.cpp:3405–3497`: Type1 wall skip-point propagation.
use super::generator::Generator;
use std::collections::BTreeMap;

const PREVIOUS_LAYERS: usize = 4;

pub(super) fn prepare_all(generator: &mut Generator<'_>) {
    generator.wall_gaps = vec![Vec::new(); generator.plan.layers.len()];
    for layer_index in 0..generator.plan.layers.len() {
        prepare_layer(generator, layer_index);
    }
}

fn prepare_layer(generator: &mut Generator<'_>, layer_index: usize) {
    let layer = &generator.plan.layers[layer_index];
    let mut depths = BTreeMap::<i32, f32>::new();
    let mut additions = Vec::<(usize, [f32; 2])>::new();

    for change in &layer.changes {
        let old = generator.plan.filament_categories[change.old];
        let new = generator.plan.filament_categories[change.new];
        // WipeTower.cpp:3423–3425: wipe_depth uses the original nozzle depth even
        // when the invalid last layer later zeroes nozzle_change_depth.
        let wipe_depth = change.depth - change.nozzle_depth;
        let mut nozzle_depth = change.nozzle_depth;
        if !generator
            .plan
            .is_valid_last_layer(change.old, layer_index, layer.z)
        {
            nozzle_depth = 0.0;
        }
        let Some(block) = generator
            .plan
            .blocks
            .iter()
            .find(|block| block.category == new)
        else {
            continue;
        };
        let block_start = block.start;
        let solid_toolchange = block.layer_types[layer_index] == super::blocks::LayerType::Contact;
        let mut process_depth = *depths.entry(new).or_insert(block_start);
        if generator
            .plan
            .needs_ramming(change.old, change.new, layer_index)
        {
            if generator.plan.categories[change.old] == generator.plan.categories[change.new] {
                process_depth += nozzle_depth;
            } else if let Some(old_block) = generator
                .plan
                .blocks
                .iter()
                .find(|block| block.category == old)
            {
                *depths.entry(old).or_insert(old_block.start) += nozzle_depth;
            }
        }

        let y = if layer_index % 2 == 1 {
            process_depth + wipe_depth - layer.spacing * generator.plan.purge_gap(change.new)
        } else {
            process_depth
        };
        let x = if matches!(layer_index % 4, 1 | 2) {
            generator.plan.width
        } else {
            0.0
        };
        additions.push((layer_index, [x, y]));
        if solid_toolchange
            && generator
                .settings
                .process
                .print
                .enable_tower_interface_features
                .0
        {
            // WipeTower.cpp:3459–3466 appends the current point to this and up to
            // three preceding layers, including the current layer a second time.
            add_previous(&mut additions, layer_index, [x, y]);
        }
        depths.insert(new, process_depth + wipe_depth);
    }

    if generator
        .settings
        .process
        .print
        .enable_tower_interface_features
        .0
    {
        for block in &generator.plan.blocks {
            let block_depth = depths.get(&block.category).copied().unwrap_or(block.start);
            if block_depth + 1e-4
                >= block.start + block.layer_depths[layer_index] - generator.plan.perimeter
            {
                continue;
            }
            if block.layer_types[layer_index] != super::blocks::LayerType::Contact
                || (block_depth - block.start).abs() >= 1e-4
            {
                continue;
            }
            let perimeter = generator.plan.perimeter;
            let skip_depth = block.layer_depths[layer_index] - perimeter;
            let line_count = ((skip_depth + 0.25 * perimeter) / perimeter + 1.0) as i32;
            let grid_depth = perimeter * (line_count - 1) as f32;
            let x = if matches!(layer_index % 4, 1 | 2) {
                generator.plan.width
            } else {
                0.0
            };
            let y = if matches!(layer_index % 4, 1 | 3) {
                block_depth + grid_depth
            } else {
                block_depth
            };
            // WipeTower.cpp:3468–3493 adds this finish-raster point to the
            // current and preceding layers without changing its coordinates.
            add_previous(&mut additions, layer_index, [x, y]);
        }
    }

    for (target, point) in additions {
        generator.wall_gaps[target].push(point);
    }
}

fn add_previous(additions: &mut Vec<(usize, [f32; 2])>, layer: usize, point: [f32; 2]) {
    for offset in 0..PREVIOUS_LAYERS {
        let Some(target) = layer.checked_sub(offset) else {
            break;
        };
        additions.push((target, point));
    }
}
