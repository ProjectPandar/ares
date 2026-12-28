use std::path::PathBuf;

use crate::args::DirectSliceArgs;

pub(super) struct Masked {
    pub(super) help: bool,
    pub(super) info: bool,
    pub(super) inspect_mesh: Option<bool>,
    pub(super) inspect_paint: Option<bool>,
    pub(super) selection: Option<i32>,
    pub(super) export_settings: Option<PathBuf>,
    pub(super) export_3mf: Option<PathBuf>,
    pub(super) export_stl: bool,
    pub(super) export_stls: Option<PathBuf>,
    pub(super) export_slicedata: Option<PathBuf>,
    pub(super) load_slicedata: Option<PathBuf>,
}

impl Masked {
    pub(super) fn take(args: &mut DirectSliceArgs) -> Self {
        Self {
            help: std::mem::replace(&mut args.help, false),
            info: std::mem::replace(&mut args.info, false),
            inspect_mesh: args.inspect_mesh.take(),
            inspect_paint: args.inspect_paint.take(),
            selection: args.selection.take(),
            export_settings: args.export_settings.take(),
            export_3mf: args.export_3mf.take(),
            export_stl: std::mem::replace(&mut args.export_stl, false),
            export_stls: args.export_stls.take(),
            export_slicedata: args.export_slicedata.take(),
            load_slicedata: args.load_slicedata.take(),
        }
    }

    pub(super) fn restore(self, args: &mut DirectSliceArgs) {
        args.help = self.help;
        args.info = self.info;
        args.inspect_mesh = self.inspect_mesh;
        args.inspect_paint = self.inspect_paint;
        args.selection = self.selection;
        args.export_settings = self.export_settings;
        args.export_3mf = self.export_3mf;
        args.export_stl = self.export_stl;
        args.export_stls = self.export_stls;
        args.export_slicedata = self.export_slicedata;
        args.load_slicedata = self.load_slicedata;
    }
}
