//! Target- and feature-gated parallel iteration matching upstream `tbb::parallel_for`
//! loops with cooperative [`CancelToken`] short-circuiting.

use crate::{CancelToken, SliceError};

pub(crate) fn par_map_try<T, U, F>(
    items: Vec<T>,
    cancel: &CancelToken,
    f: F,
) -> Result<Vec<U>, SliceError>
where
    T: Send,
    U: Send,
    F: Fn(T) -> Result<U, SliceError> + Sync + Send,
{
    cancel.check()?;
    #[cfg(all(
        feature = "parallel",
        any(not(target_arch = "wasm32"), feature = "wasm-threads")
    ))]
    if items.len() > 1 {
        use rayon::prelude::*;
        let results = items
            .into_par_iter()
            .map(|item| {
                cancel.check()?;
                f(item)
            })
            .collect::<Vec<_>>();
        return results.into_iter().collect();
    }
    items
        .into_iter()
        .map(|item| {
            cancel.check()?;
            f(item)
        })
        .collect()
}

pub(crate) fn par_range_map_try<U, F>(
    len: usize,
    cancel: &CancelToken,
    f: F,
) -> Result<Vec<U>, SliceError>
where
    U: Send,
    F: Fn(usize) -> Result<U, SliceError> + Sync + Send,
{
    cancel.check()?;
    #[cfg(all(
        feature = "parallel",
        any(not(target_arch = "wasm32"), feature = "wasm-threads")
    ))]
    if len > 1 {
        use rayon::prelude::*;
        let results = (0..len)
            .into_par_iter()
            .map(|index| {
                cancel.check()?;
                f(index)
            })
            .collect::<Vec<_>>();
        return results.into_iter().collect();
    }
    (0..len)
        .map(|index| {
            cancel.check()?;
            f(index)
        })
        .collect()
}

/// Preserve input order when jobs can fail with distinct geometry errors.
pub(crate) fn par_range_map_ordered_try<U, F>(
    len: usize,
    cancel: &CancelToken,
    f: F,
) -> Result<Vec<U>, SliceError>
where
    U: Send,
    F: Fn(usize) -> Result<U, SliceError> + Sync + Send,
{
    par_range_map_try(len, cancel, f)
}

pub(crate) fn par_chunks_mut_try<T, F>(
    items: &mut [T],
    chunk_size: usize,
    cancel: &CancelToken,
    f: F,
) -> Result<(), SliceError>
where
    T: Send,
    F: Fn(usize, &mut [T]) -> Result<(), SliceError> + Sync + Send,
{
    cancel.check()?;
    let chunk_size = chunk_size.max(1);
    #[cfg(all(
        feature = "parallel",
        any(not(target_arch = "wasm32"), feature = "wasm-threads")
    ))]
    if items.len() > chunk_size {
        use rayon::prelude::*;
        let results = items
            .par_chunks_mut(chunk_size)
            .enumerate()
            .map(|(chunk_index, chunk)| {
                cancel.check()?;
                f(chunk_index * chunk_size, chunk)
            })
            .collect::<Vec<_>>();
        return results.into_iter().collect();
    }
    for (chunk_index, chunk) in items.chunks_mut(chunk_size).enumerate() {
        cancel.check()?;
        f(chunk_index * chunk_size, chunk)?;
    }
    Ok(())
}

pub(crate) fn par_for_each_mut_try<T, F>(
    items: &mut [T],
    cancel: &CancelToken,
    f: F,
) -> Result<(), SliceError>
where
    T: Send,
    F: Fn(usize, &mut T) -> Result<(), SliceError> + Sync + Send,
{
    cancel.check()?;
    #[cfg(all(
        feature = "parallel",
        any(not(target_arch = "wasm32"), feature = "wasm-threads")
    ))]
    if items.len() > 1 {
        use rayon::prelude::*;
        let results = items
            .par_iter_mut()
            .enumerate()
            .map(|(i, item)| {
                cancel.check()?;
                f(i, item)
            })
            .collect::<Vec<_>>();
        return results.into_iter().collect();
    }
    items.iter_mut().enumerate().try_for_each(|(i, item)| {
        cancel.check()?;
        f(i, item)
    })
}
