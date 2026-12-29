use super::super::materialize::ExtrusionPath;

#[derive(Clone, Debug, PartialEq)]
pub(in crate::project_slice) enum GapFillEntity {
    Path(ExtrusionPath),
    Loop(Vec<ExtrusionPath>),
    MultiPath(Vec<ExtrusionPath>),
}

impl GapFillEntity {
    pub(in crate::project_slice) fn paths(&self) -> &[ExtrusionPath] {
        match self {
            Self::Path(path) => std::slice::from_ref(path),
            Self::Loop(paths) | Self::MultiPath(paths) => paths,
        }
    }

    pub(in crate::project_slice) fn paths_mut(&mut self) -> &mut [ExtrusionPath] {
        match self {
            Self::Path(path) => std::slice::from_mut(path),
            Self::Loop(paths) | Self::MultiPath(paths) => paths,
        }
    }
}

#[derive(Debug, Default, PartialEq)]
pub(in crate::project_slice) struct GapFillCollection {
    pub(in crate::project_slice) entities: Vec<GapFillEntity>,
}
