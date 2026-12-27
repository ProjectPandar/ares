use crate::args::DirectSliceArgs;

use super::preflight;

/// Input and option route flags for the direct `--export-3mf` action.
pub(super) struct Route {
    pub(super) obj_input: bool,
    pub(super) amf_input: bool,
    pub(super) amf_sliced: bool,
    pub(super) stl: bool,
    pub(super) sliced: bool,
    pub(super) stl_unsliced: bool,
    pub(super) stl_selected: bool,
    pub(super) arranged_stl: bool,
    pub(super) plain_multi: bool,
    pub(super) plain_multi_unsliced: bool,
    pub(super) plain_multi_sliced: bool,
    pub(super) placement: ares_core::Placement,
    pub(super) orient_stl: bool,
    pub(super) multi: bool,
}

impl Route {
    pub(super) fn new(args: &DirectSliceArgs) -> Self {
        let (all_stl, obj_input) = preflight::input_extensions(&args.inputs);
        let amf_input = preflight::single_amf_or_drc(&args.inputs);
        let amf_sliced = amf_input && matches!(args.selection, Some(0 | 1));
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
        // OrcaSlicer.cpp:4040-4055,5051-5066,6423: multi-STL/cloned `--slice 0` runs for
        // auto-arrange, `--arrange 1`, and `--arrange 0`.
        let arranged_stl = stl && several && args.selection == Some(0);
        let stl_multi_unsliced = stl && several && args.selection.is_none_or(|plate| plate > 1);
        let plain_multi = !stl
            && (args.inputs.len() > 1
                || args.inputs.iter().any(|path| {
                    !path
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| {
                            ext.eq_ignore_ascii_case("3mf")
                                || ext.eq_ignore_ascii_case("stl")
                                || ext.eq_ignore_ascii_case("obj")
                                || ext.eq_ignore_ascii_case("amf")
                                || ext.eq_ignore_ascii_case("drc")
                        })
                }));
        let plain_multi_unsliced = plain_multi && args.selection.is_none();
        let plain_multi_sliced = plain_multi && args.selection.is_some();
        let placement = if args.arrange.disabled() {
            ares_core::Placement::None
        } else {
            ares_core::Placement::Arrange
        };
        let orient_stl = args.orient == Some(1) && (stl || amf_sliced || plain_multi_sliced);
        let multi = arranged_stl
            || stl_multi_unsliced
            || stl_multi_slice
            || plain_multi_unsliced
            || plain_multi_sliced;
        Self {
            obj_input,
            amf_input,
            amf_sliced,
            stl,
            sliced,
            stl_unsliced,
            stl_selected,
            arranged_stl,
            plain_multi,
            plain_multi_unsliced,
            plain_multi_sliced,
            placement,
            orient_stl,
            multi,
        }
    }
}
