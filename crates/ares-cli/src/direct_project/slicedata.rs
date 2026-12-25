use ares_core::{ConfigOverrides, SliceDataLoad, SliceError, SlicerContext};

use crate::args::DirectSliceArgs;

use super::presets::ProjectPresets;

pub(super) struct ProbeArgs<'a, 'b> {
    pub(super) overrides: &'a ConfigOverrides,
    pub(super) context: &'a SlicerContext<'b>,
}

pub(super) fn resolve(
    args: &DirectSliceArgs,
    (bytes, filename): (&[u8], &str),
    plate: u32,
    presets: &ProjectPresets<'_>,
    probe: ProbeArgs<'_, '_>,
) -> SliceDataLoad {
    let ProbeArgs { overrides, context } = probe;
    let load = if let Some(directory) = args.slice_load_slicedata() {
        crate::slice_cache::load_payload(Some(directory))
    } else {
        SliceDataLoad::new()
    };
    if load.is_empty() {
        return load;
    }
    let (catalog, refresh) = match presets {
        ProjectPresets::Saved {
            catalog, refresh, ..
        } => (catalog.as_deref(), refresh.as_deref()),
        ProjectPresets::Replace(..) => (None, None),
    };
    let probe = context.clone_for_probe().with_slicedata_load(load.clone());
    match ares_core::probe_slicedata_load(
        (bytes, filename),
        (
            args.allow_newer_file,
            args.repair == Some(true),
            Some(plate),
            overrides,
            args.orient == Some(1),
        ),
        (catalog, refresh),
        probe,
    ) {
        Err(SliceError::SliceData(_)) => SliceDataLoad::new(),
        _ => load,
    }
}
