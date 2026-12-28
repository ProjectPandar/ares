//! Arguments shared by the post-export processor checks.

pub(super) type CheckContext<'a, 'b> = (
    Option<&'a super::super::PreparedPostClassicTraversal>,
    Option<super::PrecomputedPass1<'a>>,
    Option<super::super::hybrid::ExportDiagnostics<'b>>,
    bool,
    &'a [usize],
);
