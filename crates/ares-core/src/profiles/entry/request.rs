use super::ProfileSliceRequest;
use crate::ModelFileDecisions;

/// The upstream composition of explicitly selected presets: the plater's
/// `PresetBundle::full_fff_config` or the CLI's `--load-settings`
/// (`OrcaSlicer.cpp:2251-2254,3097-3103,3403-3408,3616-3621`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Composition {
    Gui,
    Cli,
}

/// The plater's request: an explicit selection composes as `PresetBundle::full_fff_config`.
#[derive(Clone, Copy, Debug)]
pub struct GuiProfileSliceRequest<'a>(pub ProfileSliceRequest<'a>);

/// A browser model-file request: the plater's selected presets plus the
/// answers the unit and multipart questions gave (`Plater.cpp:9908-9964`).
#[derive(Clone, Copy, Debug)]
pub struct GuiModelFileRequest<'a> {
    pub request: ProfileSliceRequest<'a>,
    pub decisions: ModelFileDecisions,
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::ProfileSliceRequest<'_> {}
    impl Sealed for super::GuiProfileSliceRequest<'_> {}
    impl Sealed for super::GuiModelFileRequest<'_> {}
}

/// A selected-profile request and the composition its type names.
pub trait ProfileRequest<'a>: sealed::Sealed + Copy {
    fn request(self) -> ProfileSliceRequest<'a>;
    fn composition(self) -> Composition;
    fn model_file_decisions(self) -> ModelFileDecisions {
        ModelFileDecisions::default()
    }
}

impl<'a> ProfileRequest<'a> for ProfileSliceRequest<'a> {
    fn request(self) -> ProfileSliceRequest<'a> {
        self
    }

    fn composition(self) -> Composition {
        Composition::Cli
    }
}

impl<'a> ProfileRequest<'a> for GuiProfileSliceRequest<'a> {
    fn request(self) -> ProfileSliceRequest<'a> {
        self.0
    }

    fn composition(self) -> Composition {
        Composition::Gui
    }
}

impl<'a> ProfileRequest<'a> for GuiModelFileRequest<'a> {
    fn request(self) -> ProfileSliceRequest<'a> {
        self.request
    }

    fn composition(self) -> Composition {
        Composition::Gui
    }

    fn model_file_decisions(self) -> ModelFileDecisions {
        self.decisions
    }
}
