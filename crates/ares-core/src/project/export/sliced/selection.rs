use std::collections::BTreeMap;

use super::super::{
    package::EffectivePlate,
    saved_assets::{ImageChanges, PlateImages},
};
use super::object_ids::{
    arranged_plate_object_offset, arranges, print_object_id_for_plates, validate_saved_objects,
};
use super::repetitions::{Repetitions, sort_objects};
use super::{
    CliSavedSlicedProject, ConfigOverrides, MeshResources, NativeRefreshPresets,
    PresetCatalogHandle, ProjectPresetRefresh, SavedArchiveConfig, SavedSlicedReplacement,
    SliceError, Sliced, SlicedPlate, SlicerContext, custom_gcodes, geometry, invalid,
    placed::{PlacedPlates, place_model},
    sliced_member, write_package,
};
use crate::{
    CliPlateFailure, CliUpwardMachine, LoadSettingsSliceRequest,
    options::flush_matrix,
    profiles::{Placement, entry::load_settings::with_load_settings_source},
    project_slice::{ProjectInput, ProjectSource, cli_loaded_input, slice_saved_archive_plates},
};

fn source_index_for_copy(
    object: &crate::ProjectObject,
    sources: &[crate::ProjectObject],
) -> Option<usize> {
    sources.iter().position(|source| {
        object
            .name()
            .strip_prefix(source.name())
            .and_then(|rest| rest.strip_prefix('_'))
            .is_some_and(|copy| !copy.is_empty() && copy.bytes().all(|byte| byte.is_ascii_digit()))
            && source.source_model_path() == object.source_model_path()
            && source.object_overrides() == object.object_overrides()
            && source.region_overrides() == object.region_overrides()
            && source.volumes().len() == object.volumes().len()
            && source
                .volumes()
                .iter()
                .zip(object.volumes())
                .all(|(left, right)| {
                    left.mesh().geometry_identity() == right.mesh().geometry_identity()
                        && left.volume_type() == right.volume_type()
                        && left.transform() == right.transform()
                })
    })
}

fn exported_object(
    object: &crate::ProjectObject,
    source_objects: &[crate::ProjectObject],
    original_objects: &[super::super::geometry::Object],
    original_ids: &BTreeMap<u32, usize>,
    (reset_restored, bbl_family): (bool, bool),
) -> Option<(u32, super::super::geometry::Object)> {
    let source = original_ids
        .get(&object.id())
        .copied()
        .or_else(|| source_index_for_copy(object, source_objects))?;
    let mut saved = original_objects[source].clone();
    saved.name = object.name().to_owned();
    saved.backup_id = if reset_restored {
        saved.backup_id_floor = 0;
        None
    } else {
        object.backup_id.filter(|_| bbl_family)
    };
    saved.instances = object
        .instances()
        .iter()
        .zip(&saved.instances)
        .map(|(instance, _)| crate::project::export::geometry::Instance {
            transform: instance.transform(),
            printable: instance.printable(),
            assemble: instance.assemble(),
        })
        .collect();
    Some((object.id(), saved))
}

fn organized_objects(
    project: &crate::Project,
    source_objects: &[crate::ProjectObject],
    original_objects: &[super::super::geometry::Object],
    flags: (bool, bool),
) -> (
    Vec<super::super::geometry::Object>,
    std::collections::BTreeSet<u32>,
) {
    let original_ids: BTreeMap<u32, usize> = source_objects
        .iter()
        .enumerate()
        .map(|(index, object)| (object.id(), index))
        .collect();
    let mut organized = Vec::with_capacity(project.objects().len());
    let mut keep = std::collections::BTreeSet::new();
    for object in project.objects() {
        let Some((id, saved)) = exported_object(
            object,
            source_objects,
            original_objects,
            &original_ids,
            flags,
        ) else {
            continue;
        };
        keep.insert(id);
        organized.push(saved);
    }
    (organized, keep)
}

pub(super) type PlateWriter<'a> =
    &'a dyn Fn(u32, &[u8], Option<&[u8]>, &SlicedPlate) -> Result<(), SliceError>;

impl CliSavedSlicedProject<'_> {
    pub fn check_selected_import(&self, plate: u32) -> Result<(), SliceError> {
        self.loaded.project().check_selected_import(plate)
    }

    pub fn plate_count(&self) -> usize {
        self.loaded.project().cli_plate_count()
    }

    pub fn validate_plate_selection(&self, selection: i32) -> Result<u32, SliceError> {
        self.loaded
            .project()
            .validate_plate_selection(selection, self.loaded.is_bbl_family_3mf())
    }

    /// Saved printer model and system name for the downward default target list.
    pub fn saved_printer_identity(&self) -> Option<crate::SavedPrinterIdentity> {
        let raw = self.loaded.embedded_raw()?;
        crate::SavedPrinterIdentity::from_raw_settings(raw).ok()
    }

    /// Evaluates downward targets against the imported plates (`OrcaSlicer.cpp:4823-4894`).
    pub fn check_downward(
        &self,
        selection: i32,
        machines: &[crate::DownwardMachine],
    ) -> Vec<String> {
        let selected = u32::try_from(selection).ok().filter(|&id| id != 0);
        let mut report = Vec::new();
        crate::downward::check_project(
            self.loaded.project(),
            selected,
            (!machines.is_empty()).then_some((machines, &mut report)),
        );
        report
    }
    pub(super) fn export_selection(
        mut self,
        filename: &str,
        (selection, min_save): (i32, bool),
        (catalog, refresh, replacement, upward): (
            Option<&PresetCatalogHandle>,
            Option<&NativeRefreshPresets>,
            Option<SavedSlicedReplacement<'_>>,
            CliUpwardMachine<'_>,
        ),
        (context, completed, overrides, publish): (
            SlicerContext<'_>,
            &mut Vec<(u32, SlicedPlate)>,
            &ConfigOverrides,
            PlateWriter<'_>,
        ),
    ) -> Result<Vec<u8>, CliPlateFailure> {
        let context = context.with_cli_load_placement(true);
        let selected =
            u32::try_from(selection).map_err(|_| invalid("invalid CLI plate selection"))?;
        let selected = (selected != 0).then_some(selected);
        let mut cover_targets = super::super::saved_assets::cover_targets(&mut self.archive)?;
        let model_metadata = context.model_metadata().to_vec();
        let full = self.loaded.project();
        if let Some(id) = selected
            && !full.plates().iter().any(|plate| plate.id() == id)
        {
            return Err(SliceError::MissingProjectPlate(id).into());
        }
        // Native ignores the plates of such a project and exports it without G-code.
        if !self.loaded.is_bbl_family_3mf() && selected.is_some_and(|id| id > 1) {
            return Err(invalid(
                "sliced export of a later plate requires a BambuStudio or OrcaSlicer project",
            )
            .into());
        }
        let transformed = super::transformed_export_project(full, &context, selected)?;
        let export_full = transformed.as_ref().unwrap_or(full);
        let mut scoped = export_full.copy_for_slice();
        scoped.prepare_import_scope(selected);
        let mut reloaded = scoped.copy_for_slice();
        reloaded = crate::plater::reload_slice_plate_membership(reloaded);
        let repetitions = selected.and_then(|plate| Repetitions::new(&reloaded, plate, &context));
        let plate_count = full.plates().len();
        let (volumes, _) = validate_saved_objects(&scoped, true).map_err(invalid)?;
        // The importer has allocated the objects and instances before it filters
        // volume assembly to the requested plate (bbs_3mf.cpp:2202–2220).
        let instances = full
            .objects()
            .iter()
            .map(|object| object.instances().len() as u32 + object.split_allocation.unwrap_or(0))
            .sum();
        let is_bbl = self.loaded.is_bbl_family_3mf();
        // `OrcaSlicer.cpp:5620-5622` (arrange branch) default-constructs
        // `Model original_model`; its `Model` (`Model.hpp:1704`) and
        // `ModelWipeTower` (`Model.hpp:1753`) ObjectBase allocations shift
        // the following `PrintObject` IDs by two.
        let mut first_id = print_object_id_for_plates(
            full.objects().len() as u32,
            volumes,
            instances,
            plate_count as u32,
        ) + repetitions.as_ref().map_or(0, Repetitions::object_ids)
            + export_full.cli_repair_id_offset;
        let image_changes = ImageChanges {
            selected,
            oriented: context.cli_orient,
            arranged: arranges(is_bbl && repetitions.is_none(), context.cli_arrange),
            recoloured: flush_matrix::recoloured(full, overrides)?,
            regenerate_thumbnails: full.is_pre_1_5_9_project(),
        };
        // Same sliced-member gate as the single-plate export, per plate id:
        // a plate whose sliced members are in the archive re-emits its
        // applied map (`bbs_3mf.cpp:8512-8515`).
        let sliced_paths: Vec<String> = self
            .archive
            .paths()
            .map(|path| path.as_str().to_owned())
            .collect();
        let (mut model, extras) = geometry::from_saved_selection(
            self.archive,
            (export_full, &scoped),
            filename,
            true,
            false,
        )?;
        model.set_backup_id_floor(geometry::backup_id_floor(full));
        if let Some(copies) = &repetitions {
            copies.append_to(&mut model);
        }
        let source_objects = scoped.objects().to_vec();
        let original_objects = std::mem::take(&mut model.objects);
        let bbl_family = export_full.documents().bbl_family_3mf;
        let mut export_project = repetitions.map_or(scoped, |copies| copies.project);
        // bbs_3mf.cpp:1969-1970,6337-6341: loaded Thumbnail_* metadata wins;
        // cover relationships only fill absent items (already merged into
        // `model.thumbnails` by `cover_thumbnails`).
        for (slot, key) in ["Thumbnail_Middle", "Thumbnail_Small"].iter().enumerate() {
            if let Some(value) = model
                .thumbnails
                .iter()
                .find(|thumbnail| &thumbnail.key == key)
                .map(|thumbnail| thumbnail.value.clone())
            {
                cover_targets[slot] = Some(value);
            }
        }
        let mut project_presets = Vec::new();
        let skip_modified_gcodes = context.skip_modified_gcodes();
        let refresh = refresh
            .filter(|_| is_bbl || replacement.is_some())
            .map(|presets| {
                if replacement.is_some() {
                    ProjectPresetRefresh::native(presets, skip_modified_gcodes)
                } else {
                    // The refreshed bed moves the plates and their instances.
                    ProjectPresetRefresh::native_cli_slice(
                        presets,
                        skip_modified_gcodes,
                        selected,
                        context.enable_timelapse,
                    )
                }
            });
        let mut members = Vec::new();
        let mut settings = Vec::new();
        let mut stored_members = Vec::new();
        let mut mesh_resources = None;
        let placed = |project: &crate::Project| {
            let reset_restored = repetitions.is_some()
                && project.cli_repetitions_arranged
                && project.cli_sliced_count.is_none();
            let (organized, keep) = organized_objects(
                project,
                &source_objects,
                &original_objects,
                (reset_restored, bbl_family),
            );
            model.objects = organized;
            export_project = project.copy_for_slice();
            export_project.retain_objects(&keep);
            let order: Vec<u32> = export_project
                .objects()
                .iter()
                .map(crate::ProjectObject::id)
                .collect();
            stored_members = sort_objects(&mut export_project, &mut model, &order)?;
            mesh_resources = MeshResources::for_selection(&export_project);
            let object_ids: BTreeMap<u32, usize> = export_project
                .objects()
                .iter()
                .enumerate()
                .map(|(index, object)| (object.id(), index))
                .collect();
            let mut placed = place_model(project, object_ids, &mut model, overrides);
            placed.arranged |= image_changes.arranged;
            Ok(placed)
        };
        let complete = |placed: &PlacedPlates,
                        id: u32,
                        mut processed: crate::ProcessedGCode,
                        report| {
            let mut archive = processed
                .archive
                .take()
                .ok_or_else(|| invalid("sliced export requires captured plate data"))?;
            project_presets = archive.project_presets.clone();
            let count = archive.objects.len() as u32;
            publish(id, &processed.gcode, archive.statistics.as_deref(), &report)?;
            archive.plate_instances = if plate_count == 0 && !placed.arranged {
                // Only a restored plate, shrinking (OrcaSlicer.cpp:5617) or arranging
                // assigns the instances to a plate.
                Vec::new()
            } else {
                placed.members(
                    id,
                    archive.gcode_object_names,
                    &archive.model_order,
                    &archive.plate_instances,
                )
            };
            let (config, member) = sliced_member(
                processed,
                archive,
                (
                    id,
                    first_id + arranged_plate_object_offset(placed.arranged) + placed.reload_offset,
                ),
                (
                    !min_save,
                    !min_save
                        && sliced_paths.iter().any(|path| {
                            super::super::saved_assets::is_saved_sliced_member(path, id)
                        }),
                    catalog,
                    EffectivePlate::find(&placed.settings, id),
                ),
            );
            first_id += count;
            settings = config;
            members.push(member);
            completed.push((id, report));
            Ok(())
        };
        let source = ProjectSource {
            filename: "",
            transforms: context.cli_saved_transforms().to_vec(),
            validate_print: true,
            validate_post_process: context.normative_check(),
            skip_modified_gcodes,
            validate_config: true,
            validate_loaded_config: true,
            upward: Some(upward),
            ..ProjectSource::from(self.input)
        };
        let placed_plates = if let Some(SavedSlicedReplacement { presets, uptodate }) = replacement
        {
            let embedded = self.loaded.embedded_raw().cloned();
            with_load_settings_source(
                (
                    cli_loaded_input(
                        self.input,
                        Some((
                            context.cli_arrange,
                            context.cli_arrange_rotations,
                            context.cli_allow_multicolor_oneplate,
                            context.cli_align_to_y_axis,
                        )),
                        context.cli_skip_objects,
                        context.cli_repetitions,
                    ),
                    self.input,
                    embedded.as_ref(),
                ),
                LoadSettingsSliceRequest {
                    filename,
                    catalog_json: None,
                    loaded_sources: presets.loaded_sources,
                    uptodate,
                    settings: presets.settings,
                    filaments: presets.filaments,
                    plate: selected,
                    overrides,
                    placement: Placement::None,
                    orient: context.cli_orient,
                    sliced_plate: &mut SlicedPlate::default(),
                },
                refresh,
                true,
                |profile| {
                    Ok(slice_saved_archive_plates(
                        ProjectSource {
                            filename: "",
                            transforms: context.cli_saved_transforms().to_vec(),
                            loaded: Some(Box::new(self.loaded)),
                            upward: source.upward,
                            ..profile
                        },
                        SavedArchiveConfig::CliRefreshed,
                        context,
                        placed,
                        complete,
                    ))
                },
            )??
        } else {
            slice_saved_archive_plates(
                ProjectSource {
                    loaded: Some(Box::new(self.loaded)),
                    input: ProjectInput::SavedCliBytes {
                        bytes: self.input,
                        placement: context.cli_placement(),
                        arrange: context.cli_arrange,
                        allow_rotations: context.cli_arrange_rotations,
                        allow_multicolor_oneplate: context.cli_allow_multicolor_oneplate,
                        align_to_y_axis: context.cli_align_to_y_axis,
                        ensure_on_bed: context.cli_ensure_on_bed,
                        skip_objects: context.cli_skip_objects,
                        repetitions: context.cli_repetitions,
                    },
                    plate: selected,
                    overrides,
                    refresh,
                    system_catalog: catalog.filter(|_| is_bbl && refresh.is_none()),
                    cli: true,
                    cli_mixed_filament_checks: true,
                    orient: context.cli_orient,
                    ..source
                },
                SavedArchiveConfig::CliRefreshed,
                context,
                placed,
                complete,
            )?
        };
        let (plates, pause, template) = &placed_plates.custom_gcodes;
        let custom_gcodes =
            custom_gcodes::write_for_archive(plates, (pause, template), Some(&settings));
        let loaded_metadata = &model.metadata;
        let plate_count = placed_plates.settings.len();
        let previews = PlateImages::keep(
            extras.previews,
            plate_count,
            ImageChanges {
                arranged: placed_plates.arranged,
                ..image_changes
            },
        );
        write_package(
            &model.objects,
            (settings, &[]),
            Some(Sliced {
                members,
                plate_count: Some(plate_count),
                custom_gcodes,
                cover_targets,
                model_metadata,
                skip_model: min_save,
                mesh_resources,
                plate_settings: placed_plates.settings,
            }),
            (
                loaded_metadata,
                Vec::new(),
                Some(previews),
                &extras.auxiliary,
                stored_members,
                None,
                None,
                None,
                project_presets,
                model.cut_information,
            ),
            (None, false),
        )
        .map_err(Into::into)
    }
}
