use std::collections::BTreeMap;

use super::saved_assets::PreviewPolicy;
use super::{
    MeshResources, SavedPlate, deferred, geometry, invalid, project_settings, write_package,
};
use crate::{
    ConfigOverrides, ConfigSubstitution, LoadSettingsRequest, NativeRefreshPresets,
    PresetCatalogHandle, SliceError, UpwardMachineSource,
    options::flush_matrix::PreparationContext,
    profiles::ProjectPresetRefresh,
    project::{ArchiveLimits, LoadedProfileProject, ProjectArchive},
};

#[path = "saved_presets/orient.rs"]
mod orient;
#[path = "saved_presets/plates.rs"]
mod plates;
pub(crate) use plates::sliced_plate_instances;
pub(super) use plates::{assign_geometric, plate_maps};

/// Unsliced export input, with the first positional 3MF loaded before preset selection.
pub struct CliUnsliced3mf<'a> {
    input: &'a [u8],
    filename: &'a str,
    saved: Option<(ProjectArchive<'a>, Box<LoadedProfileProject>)>,
    repair: bool,
}

impl<'a> CliUnsliced3mf<'a> {
    pub fn admit(input: &'a [u8], filename: &'a str) -> Result<Self, SliceError> {
        if filename.is_empty() || filename.contains(['/', '\\', '\0']) {
            return Err(invalid(
                "export requires a source filename without a directory",
            ));
        }
        let mut saved = None;
        if filename.to_ascii_lowercase().ends_with(".3mf") {
            let mut archive = ProjectArchive::open(input, ArchiveLimits::PROJECT)
                .map_err(SliceError::model_read)?;
            if archive
                .paths()
                .any(|path| path.as_str() == "Metadata/model_settings.config")
            {
                let loaded = LoadedProfileProject::open_for_export(&mut archive)?;
                saved = Some((archive, Box::new(loaded)));
            }
        }
        Ok(Self {
            input,
            filename,
            saved,
            repair: false,
        })
    }

    /// Repair the composed saved project's volumes before orientation and arrangement.
    #[must_use]
    pub fn with_volume_repair(mut self, repair: bool) -> Self {
        self.repair = repair;
        self
    }

    pub fn substitutions(&self) -> &[ConfigSubstitution] {
        self.saved
            .as_ref()
            .map_or(&[], |(_, loaded)| loaded.substitutions())
    }

    pub fn upward_source(&self) -> Result<Option<&UpwardMachineSource>, SliceError> {
        match &self.saved {
            Some((_, loaded)) => loaded.upward_source(),
            None => Ok(None),
        }
    }

    pub fn export(self, presets: LoadSettingsRequest<'_>) -> Result<Vec<u8>, SliceError> {
        self.export_with_refresh(presets, None, None, (false, false))
    }

    pub fn export_with_refresh(
        self,
        presets: LoadSettingsRequest<'_>,
        refresh: Option<&NativeRefreshPresets>,
        catalog: Option<&PresetCatalogHandle>,
        refresh_options: (bool, bool),
    ) -> Result<Vec<u8>, SliceError> {
        self.export_with_refresh_and_overrides(
            (presets, &ConfigOverrides::default()),
            refresh,
            catalog,
            (
                refresh_options.0,
                refresh_options.1,
                false,
                (false, false, false, None),
            ),
        )
    }

    /// Apply explicit CLI config overrides after saved preset composition.
    pub fn export_with_refresh_and_overrides(
        self,
        presets: (LoadSettingsRequest<'_>, &ConfigOverrides),
        refresh: Option<&NativeRefreshPresets>,
        catalog: Option<&PresetCatalogHandle>,
        flags: (bool, bool, bool, (bool, bool, bool, Option<bool>)),
    ) -> Result<Vec<u8>, SliceError> {
        self.export_with_refresh_and_overrides_collecting(
            presets,
            refresh,
            catalog,
            flags,
            &mut Vec::new(),
        )
    }

    /// `export_with_refresh_and_overrides`, retaining orientation reports for
    /// the CLI to print (`Orient.cpp:154-203`).
    pub fn export_with_refresh_and_overrides_collecting(
        self,
        (presets, overrides): (LoadSettingsRequest<'_>, &ConfigOverrides),
        refresh: Option<&NativeRefreshPresets>,
        catalog: Option<&PresetCatalogHandle>,
        (uptodate, skip_modified_gcodes, orient, arrange): (
            bool,
            bool,
            bool,
            (bool, bool, bool, Option<bool>),
        ),
        orientations: &mut Vec<crate::OrientationReport>,
    ) -> Result<Vec<u8>, SliceError> {
        let catalog = catalog.filter(|_| {
            refresh.is_none() && presets.settings.is_empty() && presets.filaments.is_empty()
        });
        if let Some((archive, loaded)) = self.saved {
            let retained = refresh.map(|presets| {
                ProjectPresetRefresh::native(presets, skip_modified_gcodes)
                    .with_cli_uptodate(uptodate)
            });
            let (mut project, preparation) = crate::profiles::project_for_3mf_export(
                (self.input, &presets, overrides),
                loaded,
                retained,
                catalog,
            )?;
            if self.repair {
                project.repair_volumes()?;
            }
            let preview_policy = PreviewPolicy::unsliced(orient, arrange.0);
            let (project, saved_plates, reports) = orient::apply(project, orient, arrange)?;
            orientations.extend(reports);
            return export_saved(
                archive,
                self.filename,
                (&project, saved_plates),
                &preparation,
                SavedExportContext {
                    overrides,
                    preview_policy,
                },
            );
        }
        if arrange.0 {
            return Err(orient::refusal("--arrange"));
        }
        // The plain branch refuses --arrange above, so the argv rotation
        // and disabled values reaching the loader are arrange.2 and
        // arrange.1; the unsliced tuple carries no y-align argv, so the
        // arrange job default applies (`None`).
        let loaded = geometry::load(
            self.input,
            self.filename,
            geometry::PlainLoadOptions {
                allow_rotations: arrange.2,
                arrange_disabled: arrange.1,
                align_to_y_axis: None,
                orient,
                repair: self.repair,
            },
        )?;
        orientations.extend(loaded.orientation_reports);
        let (objects, embedded) = (loaded.objects, loaded.embedded);
        // A plain `.3mf` with no embedded record (no settings member and
        // no root metadata) and no preset files completes an empty config
        // from defaults (OrcaSlicer.cpp:4255-4256 after the bbs_3mf.cpp:2042
        // branch is skipped); supplied presets and STL inputs keep the
        // CLI-preset path below.
        let defaults = embedded.is_none()
            && presets.settings.is_empty()
            && presets.filaments.is_empty()
            && self.filename.to_ascii_lowercase().ends_with(".3mf");
        let arranged = defaults
            || embedded
                .as_ref()
                .is_some_and(|embedded| !embedded.bbl_family);
        let mut loaded_metadata = BTreeMap::new();
        let settings = match embedded {
            Some(embedded) => {
                loaded_metadata = embedded.metadata;
                match embedded.settings {
                    Some(settings) => {
                        project_settings::write_embedded(settings, embedded.bbl_family, overrides)?
                    }
                    // No settings member was loaded (bbs_3mf.cpp:2042 branch
                    // skipped): the empty config is completed from defaults
                    // (OrcaSlicer.cpp:4255-4256) unless preset files were
                    // supplied, which keep the CLI-preset path.
                    None if presets.settings.is_empty() && presets.filaments.is_empty() => {
                        project_settings::write_embedded(
                            crate::project::raw_settings::ProjectSettingsRaw::default(),
                            embedded.bbl_family,
                            overrides,
                        )?
                    }
                    None => project_settings::write(&presets)?,
                }
            }
            None if defaults => project_settings::write_embedded(
                crate::project::raw_settings::ProjectSettingsRaw::default(),
                false,
                overrides,
            )?,
            None => project_settings::write(&presets)?,
        };
        let saved_plates = if arranged { loaded.plates } else { Vec::new() };
        write_package(
            &objects,
            settings,
            None,
            (
                &loaded_metadata,
                saved_plates,
                None,
                Vec::new(),
                Vec::new(),
                loaded.mesh_resources,
                None,
                None,
                None,
            ),
            None,
        )
    }
}

struct SavedExportContext<'a> {
    overrides: &'a ConfigOverrides,
    preview_policy: PreviewPolicy,
}

fn export_saved(
    archive: ProjectArchive<'_>,
    filename: &str,
    (project, saved_plates): (&crate::Project, Option<Vec<SavedPlate>>),
    preparation: &PreparationContext,
    context: SavedExportContext<'_>,
) -> Result<Vec<u8>, SliceError> {
    let raw = &project.documents().project_settings_raw;
    project.settings().validate_loaded_config(raw, true)?;
    let objects = project.objects();
    let refuse =
        || deferred("expected at least one saved plate and at least one ordinary part per object");
    if objects.is_empty()
        || objects
            .iter()
            .any(|object| object.instances().is_empty() || object.volumes().is_empty())
    {
        return Err(refuse());
    }
    let (saved, extras) =
        geometry::from_saved_project_with_extras(archive, project, filename, false, true)?;
    let previews = extras
        .previews
        .and_then(|p| p.retain(context.preview_policy));
    let auxiliary = extras.auxiliary;
    let raw = project_settings::saved_settings(project, preparation, context.overrides)?;
    let settings = project_settings::write_raw(&raw)?;
    // Without a loaded ID the writer uses the instance's ObjectBase ID
    // (bbs_3mf.cpp:8596–8601): the allocated label the importer counter
    // assigns in build order (ObjectIdCounter::model_read starts at 4, each
    // object adds 3, Model.hpp:582–588; the first instance allocates 8).
    // Only the first entry per object per plate carries a loaded label
    // upstream (`obj_inst_map.emplace`, bbs_3mf.cpp:5002, applied at
    // :2498; the loader mirrors this), so later instances of one object
    // emit their allocated label here too, not the saved identify ID.
    let saved_plates = match saved_plates {
        Some(saved_plates) => saved_plates,
        None => plates::saved_plates(project).ok_or_else(refuse)?,
    };
    // Regenerated from the loaded entries, as on the scene route
    // (`bbs_3mf.cpp:9079-9126`): pause/template strings come from the
    // composed raw config.
    let custom_gcodes = crate::project::plate_custom_gcodes::save::write(
        project.plates_custom_gcodes(),
        &crate::project::plate_custom_gcodes::save::TickGCodes {
            pause: super::scene::text(&raw, "machine_pause_gcode"),
            template: super::scene::text(&raw, "template_custom_gcode"),
        },
    );
    write_package(
        &saved.objects,
        settings,
        None,
        (
            &project.documents().model_metadata,
            saved_plates,
            previews,
            auxiliary,
            crate::project::layer_height_profiles::stored_members(project.objects())?,
            MeshResources::for_project(project, true),
            None,
            custom_gcodes,
            saved.cut_information,
        ),
        None,
    )
}
