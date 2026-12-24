//! Sliced 3MF export (`OrcaSlicer.cpp:8383–8405`).
use super::super::{ArchiveLimits, CliPlatePlacement, LoadedProfileProject, ProjectArchive};
use super::saved_assets::SavedArchiveExtras;
use member::sliced_member;

mod admit;
mod records;
mod repair;
use super::{
    EffectivePlate, MeshResources, SavedModel, Sliced, deferred, geometry, invalid, write_package,
};
use crate::{
    CliPlateFailure, CliPlateFailureKind, CliUpwardMachine, ConfigOverrides, ConfigSubstitution,
    DirectProjectSliceRequest, GenerationMetadata, LoadSettingsRequest, NativeRefreshPresets,
    PresetCatalogHandle, ProcessedGCode, SliceError, SlicedPlate, SlicerContext,
    UpwardMachineSource,
    profiles::{ProjectPresetRefresh, RetainedConnectionFields},
    project_slice::SavedArchiveConfig,
};

pub use member::export_sliced_3mf;

mod custom_gcodes;
mod member;
mod object_ids;
mod plate_maps;
mod selection;

pub use object_ids::print_object_id;
use object_ids::saved_print_object_id;

mod options;
use options::{PackageOptions, oriented_export_project};

fn write_sliced_3mf_package(
    mut model: SavedModel,
    mut processed: ProcessedGCode,
    first_print_object_id: u32,
    PackageOptions {
        min_save,
        full_saved_cli_slice,
        preserve_saved_plate_metadata,
        catalog,
        mesh_resources,
        arranged,
        stored_members,
        model_metadata,
        plate_settings,
        custom_gcodes,
        plate_count,
    }: PackageOptions<'_>,
    extras: SavedArchiveExtras,
) -> Result<Vec<u8>, SliceError> {
    let archive = processed
        .archive
        .take()
        .ok_or_else(|| invalid("sliced export requires captured plate data"))?;
    let project_presets = archive.project_presets.clone();
    let loaded_metadata = &model.metadata;
    records::check_instances(&archive, &model, full_saved_cli_slice)?;
    let placement = if arranged {
        CliPlatePlacement::Arranged
    } else if full_saved_cli_slice {
        archive.cli_plate_placement
    } else {
        CliPlatePlacement::Unchanged
    };
    if placement != CliPlatePlacement::Unchanged {
        // OrcaSlicer.cpp:4681–4697,8081 exports the placed model, including
        // plate members without a printable copy (PrintApply.cpp:193–225).
        for member in &archive.plate_instances {
            let instance = model.objects[member.model_index]
                .instances
                .get_mut(member.instance_index as usize)
                .ok_or_else(|| invalid("captured plate does not match model objects"))?;
            instance.transform = member.transform;
        }
    }
    let arranged = placement == CliPlatePlacement::Arranged;
    let (settings, sliced) = sliced_member(
        processed,
        archive,
        (1, first_print_object_id + u32::from(arranged) * 2),
        (
            full_saved_cli_slice,
            preserve_saved_plate_metadata,
            catalog,
            EffectivePlate::find(&plate_settings, 1),
        ),
    );
    write_package(
        &model.objects,
        settings,
        Some(Sliced {
            members: vec![sliced],
            plate_count,
            custom_gcodes: custom_gcodes.filter(|_| extras.custom_gcodes),
            cover_targets: [
                model
                    .thumbnails
                    .iter()
                    .find(|thumbnail| thumbnail.key == "Thumbnail_Middle")
                    .map(|thumbnail| thumbnail.value.clone()),
                model
                    .thumbnails
                    .iter()
                    .find(|thumbnail| thumbnail.key == "Thumbnail_Small")
                    .map(|thumbnail| thumbnail.value.clone()),
            ],
            model_metadata,
            skip_model: min_save,
            mesh_resources,
            plate_settings,
        }),
        (
            loaded_metadata,
            Vec::new(),
            extras.previews,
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
}

/// Single-open saved 3MF slice + export: opens the source archive once to validate
/// the saved object layout, extract geometry for export, and slice plate 1; `min_save`
/// adds `SaveStrategy::SkipModel`.
pub async fn export_saved_sliced_3mf(
    input: &[u8],
    filename: &str,
    min_save: bool,
    context: SlicerContext<'_>,
) -> Result<Vec<u8>, SliceError> {
    export_saved_sliced_3mf_with_gcode(input, filename, min_save, context, None).await
}

pub async fn export_saved_sliced_3mf_with_gcode(
    input: &[u8],
    filename: &str,
    min_save: bool,
    context: SlicerContext<'_>,
    gcode: Option<&[u8]>,
) -> Result<Vec<u8>, SliceError> {
    CliSavedSlicedProject::open(input, false, SavedArchiveConfig::Secure)?.export_inner(
        filename,
        min_save,
        (None, None, None, None),
        (context, None, gcode, &ConfigOverrides::default(), None),
    )
}

/// An admitted saved archive. The CLI resolves the original machine resources before slicing
/// without reopening the archive or making the core resolve filesystem paths.
pub struct CliSavedSlicedProject<'a> {
    input: &'a [u8],
    archive: ProjectArchive<'a>,
    loaded: LoadedProfileProject,
    archive_config: SavedArchiveConfig,
}

/// An explicit preset overlay and the CLI policy for its retained kinds.
pub struct SavedSlicedReplacement<'a> {
    pub presets: LoadSettingsRequest<'a>,
    pub uptodate: bool,
}

impl<'a> CliSavedSlicedProject<'a> {
    fn open(
        input: &'a [u8],
        check_version: bool,
        archive_config: SavedArchiveConfig,
    ) -> Result<Self, SliceError> {
        if input.is_empty() {
            return Err(SliceError::model_read(SliceError::EmptyInput));
        }
        let mut archive =
            ProjectArchive::open(input, ArchiveLimits::PROJECT).map_err(SliceError::model_read)?;
        let connection_fields = match archive_config {
            SavedArchiveConfig::Cli | SavedArchiveConfig::CliRefreshed => {
                RetainedConnectionFields::Preserve
            }
            SavedArchiveConfig::Secure => RetainedConnectionFields::Reset,
        };
        let loaded = LoadedProfileProject::open_from_archive(
            &mut archive,
            check_version,
            connection_fields,
        )?;
        Ok(Self {
            input,
            archive,
            loaded,
            archive_config,
        })
    }

    pub fn substitutions(&self) -> &[ConfigSubstitution] {
        self.loaded.substitutions()
    }

    pub fn take_upward_source(&mut self) -> Result<Option<UpwardMachineSource>, SliceError> {
        self.loaded.take_upward_source()
    }

    pub fn export(
        self,
        filename: &str,
        min_save: bool,
        (system_catalog, upward): (Option<&PresetCatalogHandle>, CliUpwardMachine<'_>),
        context: SlicerContext<'_>,
    ) -> Result<Vec<u8>, SliceError> {
        self.export_inner(
            filename,
            min_save,
            (system_catalog, None, None, Some(upward)),
            (context, None, None, &ConfigOverrides::default(), None),
        )
    }

    pub fn export_with_report(
        self,
        (filename, min_save): (&str, bool),
        (system_catalog, refresh, replacement, upward): (
            Option<&PresetCatalogHandle>,
            Option<&NativeRefreshPresets>,
            Option<SavedSlicedReplacement<'_>>,
            CliUpwardMachine<'_>,
        ),
        (selection, context, completed, overrides): (
            i32,
            SlicerContext<'_>,
            &mut Vec<(u32, SlicedPlate)>,
            &ConfigOverrides,
        ),
        publish: impl Fn(&[u8], &SlicedPlate) -> Result<(), SliceError>,
    ) -> Result<Vec<u8>, CliPlateFailure> {
        if options::uses_selection(
            replacement.is_some(),
            selection,
            self.loaded.project().plates().len(),
        ) {
            return self.export_selection(
                filename,
                (selection, min_save),
                (system_catalog, refresh, upward),
                (context, completed, overrides, &publish),
            );
        }
        let mut plate = SlicedPlate::default();
        let result = match self.export_inner(
            filename,
            min_save,
            (system_catalog, refresh, replacement, Some(upward)),
            (context, Some(&mut plate), None, overrides, Some(&publish)),
        ) {
            Ok(result) => result,
            Err(error) => {
                return Err(CliPlateFailure {
                    kind: CliPlateFailureKind::Slice(Box::new(error)),
                    plate: 1,
                    report: Box::new(plate),
                });
            }
        };
        completed.push((1, plate));
        Ok(result)
    }

    fn export_inner(
        self,
        filename: &str,
        min_save: bool,
        (system_catalog, refresh, replacement, upward): (
            Option<&PresetCatalogHandle>,
            Option<&NativeRefreshPresets>,
            Option<SavedSlicedReplacement<'_>>,
            Option<CliUpwardMachine<'_>>,
        ),
        (context, mut plate, gcode, overrides, publish): (
            SlicerContext<'_>,
            Option<&mut SlicedPlate>,
            Option<&[u8]>,
            &ConfigOverrides,
            Option<selection::PlateWriter<'_>>,
        ),
    ) -> Result<Vec<u8>, SliceError> {
        let Self {
            input,
            archive,
            loaded,
            archive_config,
        } = self;
        let full_saved_cli_slice = upward.is_some() && !min_save;
        let plate_members = full_saved_cli_slice
            && replacement.is_none()
            && !context.cli_arrange.forced()
            && context.cli_saved_transforms().is_empty();
        // Forced arrange already adds its two IDs in `write_sliced_3mf_package`;
        // only the automatic non-BBL arrange branch is missing here.
        let auto_arrange = matches!(context.cli_arrange, crate::CliArrangeMode::Auto)
            && !loaded.is_bbl_family_3mf();
        let first_id = saved_print_object_id(loaded.project(), plate_members)
            .map_err(|detail| SliceError::InvalidInput(detail.into()))?
            + u32::from(auto_arrange) * 2;
        // PartPlate.cpp:8480 carries the applied plate map into PlateData;
        // the sliced archive captures the same config vector for the
        // model-settings writer (`bbs_3mf.cpp:8512-8515`).
        let preserve_saved_plate_metadata = full_saved_cli_slice
            && archive
                .paths()
                .any(|path| super::saved_assets::is_saved_sliced_member(path.as_str(), 1));
        // Stored members in upstream call order (`bbs_3mf.cpp:6691-6718`):
        // layer-height profile, layer config ranges, brim ear points.
        let mut stored_members =
            crate::project::layer_height_profiles::write(loaded.project().objects())
                .into_iter()
                .collect::<Vec<_>>();
        stored_members.extend(crate::project::layer_config_ranges::write(
            loaded.project().objects(),
        )?);
        stored_members.extend(crate::project::brim_ear_points::write(
            loaded.project().objects(),
        ));
        let (custom_gcode_plates, fallback_pause, fallback_template) =
            custom_gcodes::archive_inputs(loaded.project());
        let mut options = PackageOptions {
            min_save,
            full_saved_cli_slice,
            preserve_saved_plate_metadata,
            model_metadata: context.model_metadata().to_vec(),
            catalog: system_catalog,
            mesh_resources: full_saved_cli_slice
                .then(|| MeshResources::for_project(loaded.project(), true))
                .flatten(),
            arranged: context.cli_arrange.forced(),
            stored_members,
            plate_settings: EffectivePlate::for_project(loaded.project(), overrides),
            custom_gcodes: None,
            plate_count: Some(loaded.project().plates().len()),
        };
        let oriented_project =
            oriented_export_project(loaded.project(), context.cli_orient, Some(1))?;
        let saved_model = geometry::from_saved_project_with_extras(
            archive,
            oriented_project.as_ref().unwrap_or(loaded.project()),
            filename,
            full_saved_cli_slice,
            false,
        );
        let refresh = refresh.map(|presets| ProjectPresetRefresh::native(presets, false));
        let mut processed = crate::project_slice::slice_loaded_project_plate_with_archive(
            (input, Box::new(loaded), archive_config, plate_members),
            GenerationMetadata::default(),
            DirectProjectSliceRequest {
                plate: Some(1),
                overrides,
                system_catalog,
            },
            (
                upward,
                refresh,
                replacement.map(|replacement| (filename, replacement)),
            ),
            (
                context.with_cli_load_placement(full_saved_cli_slice),
                plate.as_deref_mut(),
            ),
        )?;
        if filename.is_empty() || filename.contains(['/', '\\', '\0']) {
            return Err(invalid(
                "export requires a source filename without a directory",
            ));
        }
        if !filename.to_ascii_lowercase().ends_with(".3mf") {
            return Err(deferred(
                "sliced export requires a saved 3MF or a captured STL model",
            ));
        }
        options.custom_gcodes = custom_gcodes::write_for_archive(
            &custom_gcode_plates,
            (&fallback_pause, &fallback_template),
            processed.archive.as_ref(),
        );
        let (mut model, extras) = saved_model?;
        member::apply_archive_transforms(&mut model, processed.archive.as_ref());
        if let Some(gcode) = gcode {
            processed.gcode = gcode.to_vec();
        }
        if let (Some(publish), Some(plate)) = (publish, plate) {
            publish(&processed.gcode, plate)?;
        }
        write_sliced_3mf_package(model, processed, first_id, options, extras)
    }
}
