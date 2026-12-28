pub(crate) struct PlainLoadOptions<'a> {
    pub(crate) allow_rotations: bool,
    pub(crate) arrange_forced: bool,
    pub(crate) arrange_disabled: bool,
    pub(crate) align_to_y_axis: Option<bool>,
    pub(crate) allow_multicolor_oneplate: Option<bool>,
    pub(crate) orient: Option<crate::OrientationDiagnostic<'a>>,
    pub(crate) transforms: &'a [crate::CliSavedProjectTransform],
    pub(crate) ensure_on_bed: bool,
    pub(crate) uptodate: bool,
    pub(crate) plate: Option<u32>,
    pub(crate) clone_objects: &'a [i32],
    pub(crate) load_filament_ids: &'a [i32],
}
