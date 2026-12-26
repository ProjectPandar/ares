use super::{PREVIEW_KEYS, preview, preview_paths, small_preview};
use crate::SliceError;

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

/// The images that a run without OpenGL keeps.
pub(in crate::project::export) struct PlateImages {
    plates: Vec<PlatePreviews>,
    primary: bool,
    encoded: bool,
    selected: Option<u32>,
}

impl PlateImages {
    /// `OrcaSlicer.cpp:5346-5373` drops the images of the sliced plates after arranging or a new
    /// colour. `:7430` keeps no primary image after orienting or arranging; `:7430-7501` clears
    /// every plate's images when `regenerate_thumbnails` is set (and headless CLI cannot render
    /// replacements at `:7512-7563`). Only when every sliced plate still has its images,
    /// `:7695-7745` drops those of the other plates and encodes the primary images again.
    pub fn keep(mut plates: Vec<PlatePreviews>, plate_count: usize, changes: ImageChanges) -> Self {
        if changes.regenerate_thumbnails {
            return Self {
                plates: Vec::new(),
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
            primary,
            encoded,
            selected: changes.selected,
        }
    }

    /// The plate whose primary image is the package cover, and whether it has a small copy.
    pub fn cover(&self) -> Option<(u32, bool)> {
        let cover = self.selected.unwrap_or(1);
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
        let stored = self.plates.iter().find(|images| images.plate == plate);
        PREVIEW_KEYS
            .into_iter()
            .zip(preview_paths(plate))
            .enumerate()
            .filter_map(move |(slot, (key, path))| {
                let entry = &stored?.files[slot];
                let emit = if slot == 0 {
                    self.primary && entry.bytes.is_some()
                } else {
                    entry.recorded
                };
                emit.then_some((key, path))
            })
    }

    /// `bbs_3mf.cpp:6530-6634`: the encoded images of all plates come before the copied files.
    pub fn write(self, entries: &mut Vec<(String, Vec<u8>)>) -> Result<(), SliceError> {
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
