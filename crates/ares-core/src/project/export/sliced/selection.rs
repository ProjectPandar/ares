use super::super::package::EffectivePlate;
use super::object_ids::{
    arrange_object_id_offset, print_object_id_for_plates, validate_saved_objects,
};
use super::repetitions::{Repetitions, next_backup_id, sort_objects};
use super::{
    CliSavedSlicedProject, ConfigOverrides, MeshResources, NativeRefreshPresets,
    PresetCatalogHandle, ProjectPresetRefresh, SavedArchiveConfig, SliceError, Sliced, SlicedPlate,
    SlicerContext, custom_gcodes, geometry, invalid, sliced_member, write_package,
};
use crate::{
    CliPlateFailure, CliUpwardMachine,
    project_slice::{ProjectInput, ProjectSource, slice_saved_archive_plates},
};

pub(super) type PlateWriter<'a> = &'a dyn Fn(&[u8], &SlicedPlate) -> Result<(), SliceError>;

impl CliSavedSlicedProject<'_> {
    pub fn check_selected_import(&self, plate: u32) -> Result<(), SliceError> {
        self.loaded.project().check_selected_import(plate)
    }

    pub fn has_single_saved_plate(&self) -> bool {
        self.loaded.embedded_raw().is_some() && self.loaded.project().plates().len() == 1
    }

    pub fn validate_plate_selection(&self, selection: i32) -> Result<u32, SliceError> {
        self.loaded
            .project()
            .validate_plate_selection(selection, self.loaded.is_bbl_family_3mf())
    }

    /// The caller keeps the in-progress plate for failures before packaging (OrcaSlicer.cpp:7134–7193).
    pub fn export_single_plate_with_gcode(
        self,
        filename: &str,
        (catalog, upward): (Option<&PresetCatalogHandle>, CliUpwardMachine<'_>),
        (context, plate, overrides): (SlicerContext<'_>, &mut SlicedPlate, &ConfigOverrides),
        publish: impl Fn(&[u8], &SlicedPlate) -> Result<(), SliceError>,
    ) -> Result<Vec<u8>, SliceError> {
        self.export_inner(
            filename,
            false,
            (catalog, None, None, Some(upward)),
            (context, Some(plate), None, overrides, Some(&publish)),
        )
    }

    pub(super) fn export_selection(
        mut self,
        filename: &str,
        (selection, min_save): (i32, bool),
        (catalog, refresh, upward): (
            Option<&PresetCatalogHandle>,
            Option<&NativeRefreshPresets>,
            CliUpwardMachine<'_>,
        ),
        (context, completed, overrides, publish): (
            SlicerContext<'_>,
            &mut Vec<(u32, SlicedPlate)>,
            &ConfigOverrides,
            PlateWriter<'_>,
        ),
    ) -> Result<Vec<u8>, CliPlateFailure> {
        let selected =
            u32::try_from(selection).map_err(|_| invalid("invalid CLI plate selection"))?;
        let selected = (selected != 0).then_some(selected);
        let mut cover_targets = super::super::saved_assets::cover_targets(&mut self.archive)?;
        let model_metadata = context.model_metadata().to_vec();
        let full = self.loaded.project();
        let plate_settings = EffectivePlate::for_project(full, overrides);
        if let Some(id) = selected
            && !full.plates().iter().any(|plate| plate.id() == id)
        {
            return Err(SliceError::MissingProjectPlate(id).into());
        }
        let transformed = super::transformed_export_project(full, &context, selected)?;
        let mut scoped = transformed.unwrap_or_else(|| full.copy_for_slice());
        scoped.prepare_import_scope(selected);
        let repetitions = selected.and_then(|plate| Repetitions::new(&scoped, plate, &context));
        let plate_count = full.plates().len();
        let copy_backup_id = repetitions.as_ref().map(|_| next_backup_id(full));
        let (volumes, _) = validate_saved_objects(&scoped, false).map_err(invalid)?;
        // The importer has allocated the objects and instances before it filters
        // volume assembly to the requested plate (bbs_3mf.cpp:2202–2220).
        let instances = full
            .objects()
            .iter()
            .map(|object| object.instances().len() as u32 + object.split_allocation_extra())
            .sum();
        let is_bbl = self.loaded.is_bbl_family_3mf();
        // `OrcaSlicer.cpp:5620-5622` (arrange branch) default-constructs
        // `Model original_model`; its `Model` (`Model.hpp:1704`) and
        // `ModelWipeTower` (`Model.hpp:1753`) ObjectBase allocations shift
        // the following `PrintObject` IDs by two.
        let mut first_id =
            print_object_id_for_plates(
                full.objects().len() as u32,
                volumes,
                instances,
                plate_count as u32,
            ) + arrange_object_id_offset(is_bbl && repetitions.is_none(), context.cli_arrange)
                + repetitions.as_ref().map_or(0, Repetitions::object_ids);
        // Same sliced-member gate as the single-plate export, per plate id:
        // a plate whose sliced members are in the archive re-emits its
        // applied map (`bbs_3mf.cpp:8512-8515`).
        let sliced_paths: Vec<String> = self
            .archive
            .paths()
            .map(|path| path.as_str().to_owned())
            .collect();
        let arranged = context.cli_arrange.forced()
            || (!context.cli_arrange.disabled() && !self.loaded.is_bbl_family_3mf());
        let (mut model, extras) =
            geometry::from_saved_selection(self.archive, (full, &scoped), filename, true, false)?;
        if let Some(copies) = &repetitions {
            copies.append_to(&mut model);
        }
        let mut placed = repetitions.map_or(scoped, |copies| copies.project);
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
        let custom_gcodes = extras
            .custom_gcodes
            .then(|| custom_gcodes::write(full))
            .flatten();
        let mut project_presets = Vec::new();
        let refresh = refresh
            .filter(|_| is_bbl)
            .map(|presets| ProjectPresetRefresh::native(presets, false));
        let mut members = Vec::new();
        let mut settings = Vec::new();
        let mut placement = Vec::new();
        let missing = || invalid("sliced object is missing from the saved export scope");
        slice_saved_archive_plates(
            ProjectSource {
                filename: "",
                loaded: Some(Box::new(self.loaded)),
                input: ProjectInput::SavedCliBytes {
                    bytes: self.input,
                    placement: None,
                    arrange: context.cli_arrange,
                    allow_rotations: context.cli_arrange_rotations,
                    allow_multicolor_oneplate: context.cli_allow_multicolor_oneplate,
                    align_to_y_axis: context.cli_align_to_y_axis,
                    transforms: context.cli_saved_transforms,
                    ensure_on_bed: context.cli_ensure_on_bed,
                    skip_objects: context.cli_skip_objects,
                    repetitions: context.cli_repetitions,
                },
                plate: selected,
                overrides,
                refresh,
                system_catalog: catalog.filter(|_| is_bbl && refresh.is_none()),
                upward: Some(upward),
                validate_print: true,
                validate_post_process: true,
                validate_config: true,
                validate_loaded_config: true,
                cli: true,
                cli_mixed_filament_checks: true,
                orient: context.cli_orient,
                ..ProjectSource::from(self.input)
            },
            SavedArchiveConfig::CliRefreshed,
            context,
            |(id, order), mut processed, report| {
                let mut archive = processed
                    .archive
                    .take()
                    .ok_or_else(|| invalid("sliced export requires captured plate data"))?;
                project_presets = archive.project_presets.clone();
                if placement.is_empty() {
                    placement = order.to_vec();
                    placement.retain(|(id, _)| placed.objects().iter().any(|o| o.id() == *id));
                }
                for instance in &mut archive.plate_instances {
                    let object = archive.model_order[instance.model_index];
                    instance.model_index = placement
                        .iter()
                        .position(|(id, _)| *id == object)
                        .ok_or_else(missing)?;
                }
                if arranged {
                    apply_arranged_transforms(&mut model, &archive);
                }
                let count = archive.objects.len() as u32;
                publish(&processed.gcode, &report)?;
                let (config, member) = sliced_member(
                    processed,
                    archive,
                    (id, first_id),
                    (
                        !min_save,
                        !min_save
                            && sliced_paths.iter().any(|path| {
                                super::super::saved_assets::is_saved_sliced_member(path, id)
                            }),
                        catalog,
                        EffectivePlate::find(&plate_settings, id),
                    ),
                );
                first_id += count;
                settings = config;
                members.push(member);
                completed.push((id, report));
                Ok(())
            },
        )?;
        let order: Vec<u32> = placement.iter().map(|(id, _)| *id).collect();
        let stored_members = sort_objects(&mut placed, &mut model, &order, copy_backup_id)?;
        let mesh_resources = MeshResources::for_selection(&placed);
        for (object, (_, transforms)) in model.objects.iter_mut().zip(placement) {
            for (instance, transform) in object.instances.iter_mut().zip(transforms) {
                instance.transform = transform;
            }
        }
        let loaded_metadata = &model.metadata;
        let plate_count = if selected.is_none() {
            members.len()
        } else {
            plate_count
        };
        write_package(
            &model.objects,
            settings,
            &[],
            Some(Sliced {
                members,
                plate_count: Some(plate_count),
                custom_gcodes,
                cover_targets,
                model_metadata,
                skip_model: min_save,
                mesh_resources,
                plate_settings,
            }),
            (
                loaded_metadata,
                Vec::new(),
                extras
                    .previews
                    .filter(|p| selected.is_none_or(|id| id == p.plate)),
                extras.auxiliary,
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

fn apply_arranged_transforms(
    model: &mut crate::project::export::SavedModel,
    archive: &crate::SlicedArchive,
) {
    for member in &archive.plate_instances {
        let Some(instance) = model
            .objects
            .get_mut(member.model_index)
            .and_then(|object| object.instances.get_mut(member.instance_index as usize))
        else {
            continue;
        };
        instance.transform = member.transform;
    }
}
