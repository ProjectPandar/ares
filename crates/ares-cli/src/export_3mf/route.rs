use std::path::PathBuf;

use crate::args::DirectSliceArgs;

use super::{preflight, stl};

/// Input and option route flags for the direct `--export-3mf` action.
pub(super) struct Route {
    pub(super) obj_input: bool,
    pub(super) stl: bool,
    pub(super) sliced: bool,
    pub(super) stl_unsliced: bool,
    pub(super) stl_selected: bool,
    pub(super) arranged_stl: bool,
    pub(super) plain_multi: bool,
    pub(super) plain_multi_unsliced: bool,
    pub(super) publish_stl_gcode: bool,
    pub(super) loose_gcode: Option<PathBuf>,
    pub(super) placement: ares_core::Placement,
    pub(super) orient_stl: bool,
    pub(super) multi: bool,
}

impl Route {
    pub(super) fn new(args: &DirectSliceArgs) -> Self {
        let (all_stl, obj_input) = preflight::input_extensions(&args.inputs);
        // OrcaSlicer.cpp:1940-1967 adds the clones of one input as further objects.
        let clones = crate::direct_stl::clone_objects::active(args);
        let stl = all_stl || (obj_input && (clones || matches!(args.selection, Some(0 | 1))));
        let sliced = args.selection.is_some();
        let several = args.inputs.len() > 1 || clones;
        let single_stl = stl && args.inputs.len() == 1;
        let stl_multi_slice = stl && several && args.selection == Some(1);
        let stl_unsliced = stl && args.selection.is_some_and(|plate| plate > 1);
        let stl_invalid = single_stl && args.selection.is_some_and(|plate| plate < 0);
        let stl_selected = stl_unsliced || stl_invalid;
        let explicit_presets = args.load_settings.is_some() && args.load_filaments.is_some();
        let arranged_stl = stl && several && args.selection == Some(0);
        let stl_multi_unsliced = stl && several && args.selection.is_none_or(|plate| plate > 1);
        let plain_multi = !stl
            && args.inputs.len() > 1
            && args.inputs.iter().all(|path| {
                path.extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
            });
        let plain_multi_unsliced = plain_multi && args.selection.is_none_or(|plate| plate > 1);
        let stl_slice_route = single_stl && matches!(args.selection, Some(0 | 1));
        let publish_stl_gcode =
            (stl_slice_route || arranged_stl || stl_multi_slice) && explicit_presets;
        let loose_gcode = stl::loose_gcode(args, publish_stl_gcode);
        let placement = if args.arrange.disabled() {
            ares_core::Placement::None
        } else {
            ares_core::Placement::Arrange
        };
        let orient_stl = args.orient == Some(1) && stl;
        let multi = arranged_stl || stl_multi_unsliced || stl_multi_slice || plain_multi_unsliced;
        Self {
            obj_input,
            stl,
            sliced,
            stl_unsliced,
            stl_selected,
            arranged_stl,
            plain_multi,
            plain_multi_unsliced,
            publish_stl_gcode,
            loose_gcode,
            placement,
            orient_stl,
            multi,
        }
    }
}
