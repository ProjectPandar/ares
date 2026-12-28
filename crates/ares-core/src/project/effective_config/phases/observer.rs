use super::{BoundedProjectUsage, GroupedPrintObjects, ResolvedProjectObject};
use crate::{ProjectSettings, options::project_fdm_normalization::ProjectFdmNormalizationKey};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum NormalizeFdm2Pass {
    ColdFirst,
    FirstLate,
    PostRegion,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum MaterializationPass {
    First,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum CandidatePass {
    Final,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum UsagePass {
    FirstPreRegion,
    PostRegion,
    FinalPostNormalize,
}

pub(super) trait PhaseObserver {
    fn normalize_fdm_1(&mut self, _settings: &ProjectSettings) {}
    fn normalize_fdm_2(
        &mut self,
        _pass: NormalizeFdm2Pass,
        _counts: (usize, usize),
        _changed_keys: &[ProjectFdmNormalizationKey],
        _settings: &ProjectSettings,
    ) {
    }
    fn materialize(
        &mut self,
        _pass: MaterializationPass,
        _source: &ProjectSettings,
        _materialized: &ProjectSettings,
    ) {
    }
    fn validate_and_group(&mut self, _pass: MaterializationPass, _groups: &GroupedPrintObjects) {}
    fn resolve_object_shells(&mut self, _resolved: &[ResolvedProjectObject]) {}
    fn candidates(&mut self, _pass: CandidatePass, _resolved: &[ResolvedProjectObject]) {}
    fn usage(
        &mut self,
        _pass: UsagePass,
        _usage: &BoundedProjectUsage,
        _resolved: &[ResolvedProjectObject],
        _settings: (&ProjectSettings, &ProjectSettings),
    ) {
    }
    fn resolve_views(&mut self, _settings: &ProjectSettings) {}
}

pub(super) struct NoopObserver;
impl PhaseObserver for NoopObserver {}
