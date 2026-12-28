//! Per-catalog query caches: resolved compatibility candidates, expression
//! configs, inclusion exclusions and lookups shared by repeated queries.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

use super::chain::MissingParentLink;
use crate::{
    ProfileKind, SliceError,
    profiles::{catalog::Catalog, fragment::metadata::ParsedMetadata},
};

pub(in crate::profiles) struct QueryCache {
    len: usize,
    metadata: Vec<OnceLock<Result<ParsedMetadata, SliceError>>>,
    candidates: Vec<OnceLock<Result<crate::profiles::compatible::checks::Candidate, SliceError>>>,
    missing_parents: Vec<OnceLock<Option<MissingParentLink>>>,
    pub(in crate::profiles) library_exclusions:
        OnceLock<Result<BTreeMap<usize, BTreeSet<String>>, SliceError>>,
    selectable: OnceLock<[Vec<usize>; 3]>,
}

impl QueryCache {
    pub(in crate::profiles) fn new(len: usize) -> Self {
        Self {
            len,
            metadata: (0..len).map(|_| OnceLock::new()).collect(),
            candidates: (0..len).map(|_| OnceLock::new()).collect(),
            missing_parents: (0..len).map(|_| OnceLock::new()).collect(),
            library_exclusions: OnceLock::new(),
            selectable: OnceLock::new(),
        }
    }
}

impl Clone for QueryCache {
    fn clone(&self) -> Self {
        Self::new(self.len)
    }
}

impl Catalog {
    pub(in crate::profiles) fn query_cache(&self) -> &QueryCache {
        self.query_cache
            .get_or_init(|| QueryCache::new(self.records.len()))
    }

    pub(in crate::profiles) fn invalidate_query_cache(&mut self) {
        self.query_cache = OnceLock::new();
    }

    pub(in crate::profiles) fn cached_metadata(
        &self,
        position: usize,
    ) -> Result<&ParsedMetadata, SliceError> {
        match self.query_cache().metadata[position]
            .get_or_init(|| crate::profiles::compatible::checks::metadata_patch(self, position))
        {
            Ok(value) => Ok(value),
            Err(error) => Err(error.clone()),
        }
    }

    pub(in crate::profiles) fn cached_candidate(
        &self,
        position: usize,
    ) -> Result<&crate::profiles::compatible::checks::Candidate, SliceError> {
        match self.query_cache().candidates[position].get_or_init(|| {
            crate::profiles::compatible::checks::Candidate::load_uncached(self, position)
        }) {
            Ok(value) => Ok(value),
            Err(error) => Err(error.clone()),
        }
    }

    pub(in crate::profiles) fn cached_missing_parent(
        &self,
        position: usize,
    ) -> Option<MissingParentLink> {
        self.query_cache().missing_parents[position]
            .get_or_init(|| self.missing_parent_uncached(position))
            .clone()
    }

    pub(in crate::profiles) fn cached_selectable_positions(&self, kind: ProfileKind) -> Vec<usize> {
        let selectable = self
            .query_cache()
            .selectable
            .get_or_init(|| catalog_selectable_positions(self));
        selectable[kind as usize].clone()
    }

    pub(in crate::profiles) fn cached_library_exclusions(
        &self,
    ) -> Result<&BTreeMap<usize, BTreeSet<String>>, SliceError> {
        match self
            .query_cache()
            .library_exclusions
            .get_or_init(|| crate::profiles::compatible::checks::library_exclusions_uncached(self))
        {
            Ok(value) => Ok(value),
            Err(error) => Err(error.clone()),
        }
    }
}

fn catalog_selectable_positions(catalog: &Catalog) -> [Vec<usize>; 3] {
    let mut result: [Vec<usize>; 3] = std::array::from_fn(|_| Vec::new());
    for (position, record) in catalog.records.iter().enumerate() {
        let kind = record.kind;
        if catalog
            .selectable
            .get(&(kind, record.document.name.clone()))
            == Some(&position)
        {
            result[kind as usize].push(position);
        }
    }
    result
}
