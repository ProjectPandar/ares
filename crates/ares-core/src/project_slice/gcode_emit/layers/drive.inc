    while phase_index < phases.len() {
        let merged: &[(f64, schedule::LayerToPrint)] = phases[phase_index].merged;
        let phase = &phases[phase_index];
        if by_object && active_phase != Some(phase_index) {
            state.current_object = Some(phase.object); state.printed_objects.push(phase.object); active_phase = Some(phase_index);
        }
        state.layer_object_labels = None;
        let tool_ordering: &super::tool_ordering::ToolOrdering = phases[phase_index].tool_ordering;
        if by_object && group_start == 0 {
            state.most_used_extruder = tool_ordering.most_used_extruder(traversal);
        }
        if group_start >= merged.len() {
            phase_index += 1; group_start = 0; status_layer = 0;
            if let Some(phase) = phases.get(phase_index) {
                // `GCode.cpp:3359–3367` disables power loss recovery between objects.
                let plr = crate::gcode_power_loss_recovery::finish_command(
                    state.tags.is_bbl(), state.options.gcode_flavor,
                    state.options.gcode_comments, state.power_loss_recovery,
                ).into_bytes();
                state.power_loss_recovery = Default::default();
                let (origin, incoming_label_id) =
                    phase_scope(&instances, phase.object, phase.copy, traversal.scale.factor());
                let mut transition_buf = Vec::new();
                transition::emit(
                    &mut transition_buf, state,
                    transition::Transition {
                        traversal, metadata, first_layer_bounds,
                        finished_objects: phase_index,
                        initial_extruder: phase.tool_ordering.first_extruder.unwrap_or(0),
                        layer_num: chunk_index as i64 - 1, max_layer_z, origin,
                        bed_cache: &mut bed_cache, previous_boundary: previous_boundary.clone(),
                        label_inventory: &label_inventory,
                        incoming_label_id,
                    },
                )?;
                cooling_result::send_transition(
                    sink, &mut startup, first_group, (plr, transition_buf),
                    cooling::ResetToolState::from_writer(state),
                );
                second_layer_done = false;
            }
            // GCode.cpp:4704–4737 resets the belt band, not m_last_layer_z.
            if phase_index < phases.len() && state.belt.is_none() { previous_layer_z = 0.0; }
            continue;
        }
        let group_z = merged[group_start].0;
        let mut group_end = group_start;
        while group_end < merged.len() && merged[group_end].0 == group_z { group_end += 1; }
        let mut entries: Vec<schedule::LayerToPrint> = merged[group_start..group_end]
            .iter()
            .map(|&(_, entry)| entry)
            .collect();
        let mut brims = belt_brim::Chunk::new(&belt_brim, &entries);
        let (cooling_layer_index, cooling_buffer_flush) = cooling_result::metadata(
            &entries,
            traversal,
            support_layers,
            group_end == merged.len(),
        );
        group_start = group_end; motion::tool_selection::enter_config_layer(state, traversal, cooling_layer_index);
        let spiral_last_layer = group::spiral_last_layer(traversal, &entries, merged.len());
        status_layer += 1; // One status per scheduled layer (`GCode.cpp:5149,5248`).
        slicer.set_status(80, format_args!("Generating G-code: layer {status_layer}"), 0);
        if state.stop_on_template_failure() { break; }
        slicer.check_canceled()?;
        if tool_ordering.tools_for_layer(group_z).is_empty() {
            // `GCode.cpp:6630-6636,5191-5198`: empty LayerResult still feeds the spiral filter.
            spiral.begin_layer();
            spiral.process_empty_layer(spiral_last_layer);
            sink.send(Stage1Msg::EmptyLayer { layer_index: cooling_layer_index, last_layer: group_end == merged.len() });
            continue;
        }
        // GCode.cpp:4559-4594 selects the first object layer in source order,
        // or the first support layer when no object layer exists, before dispatch.
        let layer_object = entries
            .iter()
            .find(|entry| entry.object_layer.is_some())
            .or_else(|| entries.iter().find(|entry| entry.support_layer.is_some()))
            .unwrap_or(&entries[0])
            .object_index;
        let layer_config = &traversal.print_object_config(layer_object).0.object;
        state.apply_object_only(traversal, layer_object);
        entries.sort_by_key(|entry| print_position[entry.object_index]);
        max_layer_z = max_layer_z.max(f64::from(group_z as f32));
        // Chunk-wide inputs for the external motion planner
        // (`get_perimeter_spacing_external` averages the perimeter
        // spacing over every object with slices at this print z,
        // `AvoidCrossingPerimeters.cpp:511-529`).
        let chunk_perimeter_spacing = group::spacing(traversal, group_z, layer_object);
        // `get_boundary_external` translates every appended hole by its
        // print instance's shift (`AvoidCrossingPerimeters.cpp:1172-1177`),
        // so the external boundary's input is plate-frame while the
        // brim/skirt/tower copy above stays object-local.
        entry_builder.boundary_slices = if state.options.reduce_crossing_wall {
            group::boundary_slices(traversal, &entries, &instances, group_z).into()
        } else {
            std::rc::Rc::from([])
        };
        let chunk_slices = std::rc::Rc::clone(&entry_builder.boundary_slices);
        previous_boundary = Some(entry_builder.origin_boundary(traversal, &entries, chunk_perimeter_spacing));
        // The preamble fires on the first PHYSICAL layer chunk — raft layer
        // 0 included (`first_layer` is a sentinel there, so the check keys
        // off `first_group`, not `first_layer == 0`). Upstream emits the
        // filament-start g-code at the raft base, not the object base.
        if first_group {
            preamble::emit(&mut startup, state, traversal, metadata, first_layer_bounds)?;
            sink.send(Stage1Msg::Direct { bytes: std::mem::take(&mut startup), filter_fan: false });
            // `GCode.cpp:4753-4780,4806,5220-5238`: initial tower Z travel and Type 2
            // priming write directly before `process_layers`, outside `FanMover`.
            let mut tower_init = Vec::new();
            tower::emit(
                &mut tower_init,
                state,
                tower::Event::Initialize,
                tower::Input {
                    context: super::timelapse::Context {
                        traversal,
                        tool_ordering: print_ordering,
                        metadata,
                        first_layer_bounds,
                        layer: super::timelapse::TimelapseLayer {
                            index: 0,
                            z: 0.0,
                            max_z: 0.0,
                        },
                    },
                    entry: &entries[0],
                    builder: &mut entry_builder,
                    support: entries[0]
                        .support_layer
                        .map(|index| &support_layers[entries[0].object_index][index]),
                    chunk_slices: &chunk_slices,
                    spacing: chunk_perimeter_spacing,
                },
            )?;
            if !tower_init.is_empty() {
                sink.send(Stage1Msg::Direct { bytes: tower_init, filter_fan: false });
            }
            sink.send(Stage1Msg::BeginFanWindow);
            first_group = false; motion::tool_selection::enter_config_layer(state, traversal, cooling_layer_index);
        }
        // The cooling rewrite window opens after the preamble (the start
        // g-code is not part of the layer's buffered extrusions).
        let mut layer_buf = Vec::with_capacity(layer_cap);
        layer_buf.extend_from_slice(cooling::PART_FAN_MARKER);
        let output = &mut layer_buf;
        let layer_output_start = 0usize;
        // `GCode.cpp:6610–6644,6732`: change_layer uses the first physical
        // object layer (or support), not the Z used to group and order the chunk.
        let apron = brims.apron_boundary();
        let prologue = apron.is_some();
        let layer_z = if let Some(band) = apron {
            band.print_z
        } else if state.belt.is_none() || entries.len() > 1 {
            group::leading_print_z(traversal, &entries, support_layers).unwrap_or(group_z)
        } else {
            group_z
        };
        // The HEIGHT header keeps the f32-difference quirk (upstream
        // `;HEIGHT:0.200001` artifacts) while layer_z itself stays the
        // f64 print_z for template comparisons.
        // GCode.cpp:6648,6684–6689 takes the delta across instances unless
        // the incoming layer is a physical first layer.
        let first_layer = !prologue && group::on_first_layer(traversal, &entries, support_layers);
        let layer_height = if let Some(band) = apron {
            f64::from(band.height as f32)
        } else if first_layer && by_object && state.belt.is_some() {
            f64::from(layer_z as f32)
        } else {
            f64::from(layer_z as f32 - previous_layer_z as f32)
        };
        let layer_tools = tool_ordering.for_layer(group_z);
        let wiping = &layer_tools.wiping;
        farthest::begin_layer(
            state,
            traversal,
            farthest::LayerViews {
                entries: &entries,
                object_targets: farthest_object_targets,
                support: support_layers,
                instances: &instances,
            },
            layer_tools,
        );
        entry_builder.prepare_overhang(&entries, objects, state.options.nozzle_config_index);
        object_entry::prepare_spiral_layer(&mut spiral, traversal, &entries, objects);
        let mut by_tool = tool_buckets::build(tool_buckets::Input {
            traversal,
            entries: &entries,
            instances: &instances,
            copy_filter: phase.copy_filter,
            layer_tools,
            objects,
            support: support_layers,
        });
        for (tool, tour) in &by_tool {
            if first_layer && tour.has_object_or_support() {
                state.initial_filaments.record_first_layer_filament(*tool);
            }
        }
        // GCode.cpp:5139-5144 unions the actual filament instance lists.
        // Build membership before the existing tracked layer-start insertion.
        if state.tags.is_bbl() {
            state.layer_object_labels = label_inventory.layer(
                by_tool
                    .iter()
                    .flat_map(|(_, tour)| tour.instances.iter().map(|entry| entry.instance.label_id)),
            );
        }
        let belt_past_first_layer = boundary::belt::prepare(traversal, &entries, support_layers, state);
        let boundary = boundary::append(
            output,
            state,
            &mut spiral,
            boundary::Boundary {
                traversal,
                tool_ordering: print_ordering,
                layer_change_template: &layer_change_template,
                metadata,
                first_layer_bounds,
            },
            boundary::LayerBoundary {
                layer_index: chunk_index,
                layer_z,
                layer_height,
                first_layer,
                belt_past_first_layer,
                belt_prologue: prologue,
                second_layer_done: &mut second_layer_done,
                bed_cache: &mut bed_cache,
                layer_tools,
            },
        )?;
        let timelapse_context = boundary.timelapse_context;
        state.layer_index = cooling_layer_index;
        state.on_first_layer = first_layer;
        if prologue {
            brims.emit_pure_aprons(
                output, state, (timelapse_context, &instances), &layer_tools.extruders,
            )?;
            // `GCode.cpp:6168-6172,5191-5198`: belt/apron layer still feeds the reader.
            spiral.process_finished_layer(output, layer_output_start, false, spiral_last_layer);
            state.feedrate.check(traversal)?;
            cooling_result::send_layer(sink, &mut layer_cap, layer_buf, (cooling_layer_index, cooling_buffer_flush), Vec::new());
            previous_layer_z = layer_z;
            chunk_index += 1;
            state.adaptive_pa_layer = chunk_index;
            continue;
        }
        // SkirtSchedule tracks print-Z advance across sequential instances
        // (`GCode.cpp:4292–4330`), including raft chunks.
        skirt_emit::emit(
            output,
            state,
            skirt_emit::SkirtEmission {
                traversal,
                timelapse_context,
                entries: &entries,
                support: support_layers,
                skirt,
                print_z: layer_z,
                start_angle_deg: layer_config.skirt_start_angle.0,
                schedule: &mut skirt_schedule,
                entry_builder: &mut entry_builder,
                chunk_slices: &chunk_slices,
                chunk_perimeter_spacing,
            },
        )?;
        let has_tower = layer_tools.has_wipe_tower && state.wipe_tower.is_some();
        state.layer_joined = false;
        if has_tower {
            state.type2_entry_z = group::leading_print_z(traversal, &entries, support_layers)
                .unwrap_or(group_z)
                + state.options.z_offset;
            let joins = layer_tools.joins_wipe_tower_layer_below();
            state.layer_joined = joins;
            let tower = state.wipe_tower.as_mut().unwrap();
            if joins {
                tower.join_layer();
            } else {
                tower.next_layer();
            }
        }
        let last_tool = by_tool.last().map(|(tool, _)| *tool);
        let layer_ends = layer_tools.wipe_tower_layer_ends;
        let layer_toolchange = by_tool.iter().try_fold(false, |found, (tool, _)| {
            let needs = !state.extruder_selected || state.extruders.active_id() != *tool;
            let finish = Some(*tool) == last_tool && layer_ends;
            let tower = has_tower
                && state.wipe_tower.as_ref().unwrap().has_gcode(needs, finish, traversal)?;
            Ok::<_, SliceError>(found || tower || (!has_tower && needs))
        })?;
        if layer_toolchange { spiral.note_toolchange(); }
        let mut final_entry = entries[0];
        let mut active_layer = entries[0].object_layer.map(|l| [entries[0].object_index, l]);
        let mut wrapping_inserted = false;
        let mut extrusion_tools = Vec::new();
        for (tool, tool_entries) in &mut by_tool {
            if track_hybrid { extrusion_tools.push(*tool); }
            if let Some(instances) = &filament_instances {
                state.filament_instances_code = instances.encode_skip_flush(
                    tool_entries.instances.iter().map(|entry| entry.instance.label_id),
                )
                .map_err(|error| super::slicing_error(traversal, error.message().into()))?;
            }
            let needs_change = !state.extruder_selected || state.extruders.active_id() != *tool;
            let finish_layer = Some(*tool) == last_tool && layer_ends;
            // GCode.cpp:7507–7568: a tower with no output does not take
            // the pre-change inserts or call the tower writer.
            state.has_insert_timelapse_gcode |= state.farthest_point.inserted_this_layer;
            let emits_tower = has_tower
                && state.wipe_tower.as_ref().unwrap().has_gcode(needs_change, finish_layer, traversal)?;
            if emits_tower || (!has_tower && needs_change) {
                super::tool_transition::before_change(output, state, timelapse_context, has_tower)?;
            }
            if (!has_tower || emits_tower) && !wrapping_inserted {
                wrapping::emit(output, state, &timelapse_context)?;
                wrapping_inserted = true;
            }
            if emits_tower {
                tower::emit(
                    output,
                    state,
                    tower::Event::Change {
                        tool: *tool,
                        finish_layer,
                    },
                    tower::Input {
                        context: timelapse_context,
                        entry: &entries[0],
                        builder: &mut entry_builder,
                        support: entries[0]
                            .support_layer
                            .map(|index| &support_layers[entries[0].object_index][index]),
                        chunk_slices: &chunk_slices,
                        spacing: chunk_perimeter_spacing,
                    },
                )?;
            } else if !has_tower && needs_change {
                super::tool_transition::emit(output, state, *tool, timelapse_context)?;
            }
            // GCode.cpp:7579–7580: the analyzer role changes even for an empty event.
            if has_tower {
                state.last_feature = Some("Prime tower");
            }
            let entry_count = tool_entries.visits.len();
            brims.emit_layer_aprons(output, state, (*tool, timelapse_context), (&instances, active_layer, &mut entry_builder, chunk_perimeter_spacing))?;
            // GCode.cpp:7598–7600: emit `; PURGING FINISHED` even on zero visits.
            if entry_count == 0 && wiping.has_overrides() {
                output.extend_from_slice(b"; PURGING FINISHED\n");
            }
            for (pass, entry_position) in [tool_buckets::Pass::Wiping, tool_buckets::Pass::Normal]
                .into_iter()
                .filter(|pass| *pass == tool_buckets::Pass::Normal || wiping.has_overrides())
                .flat_map(|pass| (0..entry_count).map(move |position| (pass, position)))
            {
                let visit = &tool_entries.visits[entry_position];
                final_entry = tool_entries.instances[visit.instance_idx].source;
                let belt_band = brims.take_coincident(
                    final_entry.object_index,
                    *tool,
                    visit.first_visit && (pass == tool_buckets::Pass::Wiping || !wiping.has_overrides()),
                );
                tool_entry::emit(
                    output,
                    state,
                    &mut tool_entries.instances[visit.instance_idx],
                    tool_entry::Input {
                        visit,
                        traversal,
                        pass,
                        purging_finished: pass == tool_buckets::Pass::Normal
                            && entry_position == 0
                            && wiping.has_overrides(),
                        extruder_id: *tool,
                        support_layers,
                        labels: &labels,
                        emit_labels,
                        traditional_interlude: traditional_interlude && !has_tower,
                        traditional_timelapse: timelapse_gate.traditional_timelapse,
                        timelapse_context,
                        is_group_end: layer_tools.mixed_sublayers.is_empty()
                            && pass == tool_buckets::Pass::Normal
                            && entry_position + 1 == entry_count
                            && Some(*tool) == last_tool,
                        last_object_copy: &mut last_object_copy,
                        entry_builder: &mut entry_builder,
                        chunk_slices: &chunk_slices,
                        chunk_perimeter_spacing,
                        brim,
                        belt_band,
                        active_layer: &mut active_layer,
                        skirt,
                        object_skirt_done: &mut object_skirt_done,
                        spiral: &spiral,
                        layer_z,
                    },
                )?;
            }
            tool_entry::finish_mixed_tool(output, state, layer_tools, layer_z);
        }
        brims.sweep(output, state, (timelapse_context, &instances), (&mut entry_builder, chunk_perimeter_spacing))?;
        layer_end::emit_if_missing(output, state, timelapse_gate.traditional_timelapse, timelapse_context)?;
        // `GCode.cpp:5191-5198`: one filter call per finished non-nop layer before cooling.
        let spiral_enabled = spiral.body_layer() && !spiral.toolchange_disabled();
        spiral.process_finished_layer(output, layer_output_start, spiral_enabled, spiral_last_layer);
        state.feedrate.check(traversal)?;
        cooling_result::send_layer(sink, &mut layer_cap, layer_buf, (cooling_layer_index, cooling_buffer_flush), extrusion_tools);
        if state.wipe_tower.is_some() {
            final_chunk = Some((final_entry, chunk_slices, chunk_perimeter_spacing));
        }
        previous_layer_z = layer_z;
        chunk_index += 1;
        state.adaptive_pa_layer = chunk_index;
    }
