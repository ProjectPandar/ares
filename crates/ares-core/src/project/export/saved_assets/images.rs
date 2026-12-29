use super::{PREVIEW_KEYS, preview, preview_paths, small_preview};
use crate::gcode_thumbnails::{encode, encode_saved_preview};
use crate::{PlatePictures, SliceError};

/// One preview slot on a plate (`bbs_3mf.cpp:2452-2456,6583-6626,8542-8564`).
/// Archive writes require existing bytes; `no_light`/`top`/`pick` XML keys are emitted
/// whenever the plate record named a non-empty path (`recorded`).
pub(in crate::project::export) struct PreviewSlot {
    pub(super) recorded: bool,
    pub(super) bytes: Option<Vec<u8>>,
}

/// The stored images of one plate: primary, no light, top and pick.
pub(in crate::project::export) struct PlatePreviews {
    pub(super) plate: u32,
    pub(super) files: [PreviewSlot; 4],
}

impl PlatePreviews {
    fn is_complete(&self) -> bool {
        self.files.iter().all(|slot| slot.bytes.is_some())
    }
}

/// The encoded PNG members of one GUI-rendered plate.
struct RenderedPlate {
    plate: u32,
    primary: Vec<u8>,
    small: Vec<u8>,
    no_light: Vec<u8>,
    top: Vec<u8>,
    pick: Vec<u8>,
}

/// What decides which images Native keeps (`OrcaSlicer.cpp:1786-1788,3917,5268-5343,7429-7503`).
#[derive(Clone, Copy, Default)]
pub(in crate::project::export) struct ImageChanges {
    /// The plate of `--slice N`; `None` stands for all plates.
    pub selected: Option<u32>,
    pub oriented: bool,
    pub arranged: bool,
    pub recoloured: bool,
    /// `OrcaSlicer.cpp:1786-1788`: pre-1.5.9 BBL 3MF with non-empty config clears all plate images.
    pub regenerate_thumbnails: bool,
}

/// The plate images a package writes: preserved saved previews for a CLI run
/// without OpenGL, or the GUI-rendered pictures taken at export time.
pub(in crate::project::export) struct PlateImages {
    plates: Vec<PlatePreviews>,
    rendered: Vec<RenderedPlate>,
    primary: bool,
    encoded: bool,
    selected: Option<u32>,
}

impl PlateImages {
    /// Encodes the GUI's raw bottom-up RGBA pictures: `gcode_thumbnails::png::encode`
    /// for every 512 picture and `encode_saved_preview` for the 128 box-averaged small copy.
    pub fn from_pictures(
        pictures: &PlatePictures,
        selected: Option<u32>,
    ) -> Result<Self, SliceError> {
        let rendered = pictures
            .plates
            .iter()
            .map(|set| {
                let small = preview::downsample(&set.primary)?;
                Ok(RenderedPlate {
                    plate: set.plate,
                    primary: encode(&set.primary),
                    small: encode_saved_preview(&small),
                    no_light: encode(&set.no_light),
                    top: encode(&set.top),
                    pick: encode(&set.pick),
                })
            })
            .collect::<Result<Vec<_>, SliceError>>()?;
        Ok(Self {
            plates: Vec::new(),
            rendered,
            primary: true,
            encoded: false,
            selected,
        })
    }

    /// `OrcaSlicer.cpp:5346-5373` drops the images of the sliced plates after arranging or a new colour. `:7430` keeps no primary image after orienting or arranging; `:7430-7501` clears
    /// every plate's images when `regenerate_thumbnails` is set (and headless CLI cannot render
    /// replacements at `:7512-7563`). Only when every sliced plate still has its images,
    /// `:7695-7745` drops those of the other plates and encodes the primary images again.
    pub fn keep(mut plates: Vec<PlatePreviews>, plate_count: usize, changes: ImageChanges) -> Self {
        if changes.regenerate_thumbnails {
            return Self {
                plates: Vec::new(),
                rendered: Vec::new(),
                primary: false,
                encoded: false,
                selected: changes.selected,
            };
        }
        let sliced = |plate: u32| changes.selected.is_none_or(|id| id == plate);
        let primary = !changes.oriented && !changes.arranged;
        let dropped = changes.arranged || changes.recoloured;
        let encoded = primary
            && !dropped
            && (1..=plate_count as u32).filter(|&id| sliced(id)).all(|id| {
                plates
                    .iter()
                    .any(|images| images.plate == id && images.is_complete())
            });
        plates.retain(|images| {
            if sliced(images.plate) {
                !dropped
            } else {
                !encoded
            }
        });
        Self {
            plates,
            rendered: Vec::new(),
            primary,
            encoded,
            selected: changes.selected,
        }
    }

    /// The plate whose primary image is the package cover, and whether it has a small copy.
    pub fn cover(&self) -> Option<(u32, bool)> {
        let cover = self.selected.unwrap_or(1);
        if !self.rendered.is_empty() {
            let has_primary = self
                .rendered
                .iter()
                .any(|images| images.plate == cover && !images.primary.is_empty());
            return (self.primary && has_primary).then_some((cover, true));
        }
        let has_primary = self
            .plates
            .iter()
            .any(|images| images.plate == cover && images.files[0].bytes.is_some());
        (self.primary && has_primary).then_some((cover, self.encoded))
    }

    pub fn is_one_plate(&self) -> bool {
        self.selected.is_some()
    }

    /// The image keys and paths in the record of a plate (`bbs_3mf.cpp:8542-8564`).
    pub fn records(&self, plate: u32) -> impl Iterator<Item = (&'static str, String)> {
        let mut records = Vec::new();
        if self.rendered.iter().any(|images| images.plate == plate) {
            records.extend(PREVIEW_KEYS.into_iter().zip(preview_paths(plate)));
            return records.into_iter();
        }
        let Some(images) = self.plates.iter().find(|images| images.plate == plate) else {
            return records.into_iter();
        };
        for (slot, (key, path)) in PREVIEW_KEYS
            .into_iter()
            .zip(preview_paths(plate))
            .enumerate()
        {
            if self.stored_record(slot, &images.files[slot]) {
                records.push((key, path));
            }
        }
        records.into_iter()
    }

    fn stored_record(&self, slot: usize, entry: &PreviewSlot) -> bool {
        if slot == 0 {
            self.primary && entry.bytes.is_some()
        } else {
            entry.recorded
        }
    }

    /// `bbs_3mf.cpp:6530-6634`: the encoded images of all plates come before the copied files.
    pub fn write(mut self, entries: &mut Vec<(String, Vec<u8>)>) -> Result<(), SliceError> {
        if !self.rendered.is_empty() {
            for images in &mut self.rendered {
                let [primary, ..] = preview_paths(images.plate);
                entries.push((primary, std::mem::take(&mut images.primary)));
                entries.push((
                    small_preview(images.plate),
                    std::mem::take(&mut images.small),
                ));
            }
            for images in &mut self.rendered {
                let [_, no_light, ..] = preview_paths(images.plate);
                entries.push((no_light, std::mem::take(&mut images.no_light)));
            }
            for images in &mut self.rendered {
                let [_, _, top, pick] = preview_paths(images.plate);
                entries.push((top, std::mem::take(&mut images.top)));
                entries.push((pick, std::mem::take(&mut images.pick)));
            }
            return Ok(());
        }
        if self.encoded {
            for (plate, primary_bytes) in self
                .plates
                .iter()
                .filter_map(|images| Some((images.plate, images.files[0].bytes.as_deref()?)))
            {
                let [primary, ..] = preview_paths(plate);
                let (image, small) = preview::regenerate(primary_bytes)?;
                entries.push((primary, image));
                entries.push((small_preview(plate), small));
            }
        }
        let copied = usize::from(self.encoded || !self.primary);
        for images in self.plates {
            entries.extend(
                preview_paths(images.plate)
                    .into_iter()
                    .zip(images.files)
                    .skip(copied)
                    .filter_map(|(path, slot)| Some((path, slot.bytes?))),
            );
        }
        Ok(())
    }
}
