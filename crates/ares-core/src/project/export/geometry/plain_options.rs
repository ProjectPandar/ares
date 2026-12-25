pub(crate) struct PlainLoadOptions<'a> {
    pub(crate) allow_rotations: bool,
    pub(crate) arrange_disabled: bool,
    pub(crate) align_to_y_axis: Option<bool>,
    pub(crate) orient: Option<crate::OrientationDiagnostic<'a>>,
    pub(crate) repair: bool,
}
