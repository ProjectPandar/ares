use super::ProjectInput;

pub(super) fn should_fit_tower(
    source: &super::ProjectSource<'_>,
    placement: Option<crate::profiles::Placement>,
) -> bool {
    let direct_geometry = match &source.input {
        ProjectInput::ImportedStl(_)
        | ProjectInput::ImportedObj(_)
        | ProjectInput::Model(..)
        | ProjectInput::LoadedModel(..) => true,
        ProjectInput::Bytes(bytes) => {
            crate::InputFormat::detect(bytes) != crate::InputFormat::ThreeMf
        }
        _ => false,
    };
    !(direct_geometry && placement == Some(crate::profiles::Placement::None))
}
