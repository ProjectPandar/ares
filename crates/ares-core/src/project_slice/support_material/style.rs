//! Support style resolution from `SupportParameters.hpp:208–221`.

use crate::{ProcessSupportStyle, ProcessSupportType};

pub(in crate::project_slice) fn resolve(
    support_type: ProcessSupportType,
    style: ProcessSupportStyle,
) -> ProcessSupportStyle {
    use ProcessSupportStyle::{Default, Grid, Organic, Snug, TreeHybrid, TreeSlim, TreeStrong};
    let tree = match support_type {
        ProcessSupportType::NormalAuto | ProcessSupportType::NormalManual => false,
        ProcessSupportType::TreeAuto | ProcessSupportType::TreeManual => true,
    };
    match (tree, style) {
        (false, Grid | Snug) | (true, Organic | TreeHybrid | TreeSlim | TreeStrong) => style,
        (false, Default | Organic | TreeHybrid | TreeSlim | TreeStrong) => Grid,
        (true, Default | Grid | Snug) => Organic,
    }
}

pub(in crate::project_slice) fn is_organic(
    support_type: ProcessSupportType,
    style: ProcessSupportStyle,
) -> bool {
    matches!(
        support_type,
        ProcessSupportType::TreeAuto | ProcessSupportType::TreeManual
    ) && resolve(support_type, style) == ProcessSupportStyle::Organic
}

pub(in crate::project_slice) fn belt_shift(
    support_type: ProcessSupportType,
    style: ProcessSupportStyle,
) -> bool {
    matches!(
        support_type,
        ProcessSupportType::TreeAuto | ProcessSupportType::TreeManual
    ) && matches!(
        style,
        ProcessSupportStyle::Default | ProcessSupportStyle::Organic
    )
}
