//! The package-level archive writer shared by the saved, sliced and scene
//! routes (`bbs_3mf.cpp:6418`, `_save_model_to_file`).

use std::io::{Cursor, Seek, Write};

use md5::{Digest, Md5};
use zip::{ZipWriter, write::SimpleFileOptions};

use super::mesh_resources::{MeshResources, object_entries};
use super::saved_assets::{
    PREVIEW_REFERENCES, PlatePreviews, SMALL_PREVIEW, plate_gcode_checksum_name, plate_gcode_name,
    plate_json_name,
};
use super::{MODEL, SETTINGS, Sliced, geometry, invalid, scene, xml, zip_records};
use crate::SliceError;

/// One loaded plate on the unsliced saved route: its model instances as
/// (object index, identify ID) pairs in loaded order, plus the plate
/// metadata the writer copies back (`bbs_3mf.cpp:8438-8449`).
pub(super) struct SavedPlate {
    pub(super) instances: Vec<(usize, u32)>,
    pub(super) bed_type: Option<String>,
    pub(super) name: String,
    pub(super) locked: bool,
}

impl SavedPlate {
    pub(super) fn plain(instances: Vec<(usize, u32)>) -> Self {
        Self {
            instances,
            bed_type: None,
            name: String::new(),
            locked: false,
        }
    }
}

/// The package-level writer inputs shared by the saved, sliced and scene routes.
type PackageArgs<'a> = (
    Option<&'a str>,
    Vec<SavedPlate>,
    &'a [crate::project::model_settings::Metadata],
    Vec<(String, Vec<u8>)>,
    Option<MeshResources>,
);

pub(super) fn write_package(
    objects: &[geometry::Object],
    settings: Vec<u8>,
    mut sliced: Option<Sliced>,
    (orca_version, saved_plates, thumbnails, stored_members, saved_sharing): PackageArgs<'_>,
    scene: Option<&scene::SceneLayout<'_>>,
) -> Result<Vec<u8>, SliceError> {
    let sharing = sliced
        .as_mut()
        .and_then(|s| s.mesh_resources.take())
        .or(saved_sharing);
    let objects = object_entries(objects, sharing.as_ref());
    let skip_model = sliced.as_ref().is_some_and(|sliced| sliced.skip_model);
    let (mut sliced, auxiliary) = sliced.map_or((None, Vec::new()), |sliced| {
        (Some(sliced.members), sliced.auxiliary)
    });
    let sliced_output = sliced.is_some();
    let unsliced_plate_count = saved_plates.len().max(1);
    let model_settings = xml::model_settings(
        &objects,
        sliced.as_deref(),
        saved_plates.as_slice(),
        scene,
        skip_model,
    )
    .into_bytes();
    let has_previews = sliced
        .as_ref()
        .is_some_and(|members| members.iter().any(|member| member.previews.is_some()));
    let mut entries = vec![(
        "[Content_Types].xml".to_owned(),
        xml::content_types().into_bytes(),
    )];
    if let Some(sliced) = &mut sliced {
        for member in sliced {
            if let Some(PlatePreviews {
                primary,
                small,
                secondary,
            }) = member.previews.take()
            {
                entries.push((PREVIEW_REFERENCES[0].1.to_owned(), primary));
                entries.push((SMALL_PREVIEW.to_owned(), small));
                entries.extend(
                    PREVIEW_REFERENCES[1..]
                        .iter()
                        .zip(secondary)
                        .map(|((_, path), bytes)| (path.to_string(), bytes)),
                );
            }
            entries.push((plate_json_name(member.plate), member.plate_json.clone()));
        }
    }
    // bbs_3mf.cpp:7404,7437,7465: SkipModel writes no object resources, build items, object
    // files or their relationships.
    let model_objects = if skip_model { &[][..] } else { &objects[..] };
    entries.push((
        MODEL.to_owned(),
        xml::main_model(model_objects, orca_version, thumbnails).into_bytes(),
    ));
    if !skip_model {
        entries.push((
            "3D/_rels/3dmodel.model.rels".to_owned(),
            xml::relationships(objects.iter().map(|object| object.path.as_str())).into_bytes(),
        ));
    }
    entries.extend(
        model_objects
            .iter()
            .map(|object| (object.path.clone(), xml::mesh_model(object).into_bytes())),
    );
    // bbs_3mf.cpp:6690,6716: stored layer-height profiles and brim ear points precede the project settings.
    entries.extend(stored_members);
    entries.push((SETTINGS.to_owned(), settings));
    if let Some(scene) = scene {
        entries.extend(scene.layer_height_profiles());
        entries.extend(scene.cut_information()?);
    }
    let (slice_info, filament_sequence) = if let Some(sliced) = sliced {
        let slice_info = xml::slice_info_many(&sliced).into_bytes();
        let filament_sequence = xml::filament_sequence(&sliced);
        // bbs_3mf.cpp:6789-6822 writes all checksums before any G-code.
        for member in &sliced {
            entries.push((
                plate_gcode_checksum_name(member.plate),
                format!("{:X}", Md5::digest(&member.gcode)).into_bytes(),
            ));
        }
        // bbs_3mf.cpp:9005-9026 stages G-code in parallel. Keep plate-index
        // order in Ares so the archive doesn't depend on scheduling.
        let mut paths = Vec::with_capacity(sliced.len());
        for member in sliced {
            let path = plate_gcode_name(member.plate);
            paths.push(path.clone());
            entries.push((path, member.gcode));
        }
        entries.push((
            "Metadata/_rels/model_settings.config.rels".to_owned(),
            xml::gcode_relationship(paths.iter().map(String::as_str)).into_bytes(),
        ));
        (slice_info, filament_sequence)
    } else if let Some(scene) = scene {
        (
            xml::slice_info_header().into_bytes(),
            scene.filament_sequence(),
        )
    } else {
        let entries: Vec<String> = (1..=unsliced_plate_count)
            .map(|plate| {
                format!(
                    "\"plate_{plate}\":{{\"nozzle_sequence\":[],\"optimal_assignment\":[],\"sequence\":[]}}"
                )
            })
            .collect();
        (
            xml::slice_info_header().into_bytes(),
            format!("{{{}}}", entries.join(",")).into_bytes(),
        )
    };
    entries.extend([
        ("Metadata/model_settings.config".to_owned(), model_settings),
        ("Metadata/slice_info.config".to_owned(), slice_info),
        (
            "Metadata/filament_sequence.json".to_owned(),
            filament_sequence,
        ),
    ]);
    entries.extend(auxiliary);
    entries.push((
        "_rels/.rels".to_owned(),
        xml::root_relationships(has_previews).into_bytes(),
    ));
    if sliced_output {
        let stream = write_members(ZipWriter::new_stream(Vec::new()), entries)?;
        let mut bytes = stream.into_inner();
        zip_records::write_native_fields(&mut bytes)?;
        Ok(bytes)
    } else {
        write_members(ZipWriter::new(Cursor::new(Vec::new())), entries).map(Cursor::into_inner)
    }
}

fn write_members<W: Write + Seek>(
    mut writer: ZipWriter<W>,
    entries: Vec<(String, Vec<u8>)>,
) -> Result<W, SliceError> {
    // Native miniz supplies local wall time when absent; the ZIP epoch keeps
    // the envelope repeatable without changing a member payload.
    let options = SimpleFileOptions::default().last_modified_time(zip::DateTime::default());
    for (name, bytes) in entries {
        // bbs_3mf.cpp:6912–6919, 6959–7024: PNGs are stored, including
        // generated plate previews. File-backed WebP pictures use Deflate.
        let method = if name.ends_with(".png") {
            zip::CompressionMethod::Stored
        } else {
            zip::CompressionMethod::Deflated
        };
        writer
            .start_file(name, options.compression_method(method))
            .map_err(|err| invalid(err.to_string()))?;
        writer
            .write_all(&bytes)
            .map_err(|err| invalid(err.to_string()))?;
    }
    writer.finish().map_err(|err| invalid(err.to_string()))
}
