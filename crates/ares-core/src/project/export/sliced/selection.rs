use std::collections::BTreeMap;

use super::super::package::EffectivePlate;
use super::object_ids::{
    arrange_object_id_offset, print_object_id_for_plates, validate_saved_objects,
};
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
        let oriented = super::oriented_export_project(full, context.cli_orient, selected)?;
        let export_full = oriented.as_ref().unwrap_or(full);
        let mut scoped = export_full.copy_for_slice();
        scoped.prepare_import_scope(selected);
        let plate_count = full.plates().len();
        let object_ids = scoped
            .objects()
            .iter()
            .enumerate()
            .map(|(index, object)| (object.id(), index))
            .collect::<BTreeMap<_, _>>();
        let missing = || invalid("sliced object is missing from the saved export scope");
        // A file without plate records gets its plate when the slice starts.
        let plated = crate::plater::initialize_slice_plates(full.copy_for_slice());
        let membership = plated
            .plates()
            .iter()
            .filter(|plate| selected.is_none_or(|id| id == plate.id()))
            .map(|plate| {
                let view = plated.plate_view(plate.id(), selected.is_some())?;
                let indices = view
                    .objects()
                    .iter()
                    .map(|object| object_ids.get(&object.id()).copied().ok_or_else(missing))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok((plate.id(), indices))
            })
            .collect::<Result<BTreeMap<_, _>, SliceError>>()?;
        let (volumes, _) = validate_saved_objects(&scoped, false).map_err(invalid)?;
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
        ) + arrange_object_id_offset(is_bbl, context.cli_arrange);
        let mesh_resources = MeshResources::for_selection(&scoped);
        // bbs_3mf.cpp:6689,6711,6716 write the stored members of the exported
        // (import-scoped) objects, in the order of the single-plate export.
        let mut stored_members = crate::project::layer_height_profiles::write(scoped.objects())
            .into_iter()
            .collect::<Vec<_>>();
        stored_members.extend(crate::project::layer_config_ranges::write(
            scoped.objects(),
        )?);
        stored_members.extend(crate::project::brim_ear_points::write(scoped.objects()));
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
        let (mut model, extras) = geometry::from_saved_selection(
            self.archive,
            (export_full, &scoped),
            filename,
            true,
            false,
        )?;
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
        let mut placed_transforms = Vec::new();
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
                    ensure_on_bed: false,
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
            |id, mut processed, report| {
                let mut archive = processed
                    .archive
                    .take()
                    .ok_or_else(|| invalid("sliced export requires captured plate data"))?;
                project_presets = archive.project_presets.clone();
                for instance in &mut archive.plate_instances {
                    instance.model_index = membership
                        .get(&id)
                        .and_then(|indices| indices.get(instance.model_index))
                        .copied()
                        .ok_or_else(missing)?;
                    placed_transforms.push((
                        instance.model_index,
                        instance.instance_index,
                        instance.transform,
                    ));
                }
                if arranged {
                    apply_arranged_transforms(&mut model, &archive);
                } else if plate_count == 0 {
                    // Only a restored plate, shrinking (OrcaSlicer.cpp:5617) or arranging
                    // assigns the instances to a plate.
                    archive.plate_instances.clear();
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
        for (model_index, instance_index, transform) in placed_transforms {
            if let Some(instance) = model
                .objects
                .get_mut(model_index)
                .and_then(|object| object.instances.get_mut(instance_index as usize))
            {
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
            (settings, &[]),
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
