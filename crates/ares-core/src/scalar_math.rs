//! Shared scalar transcendental routines used by the slicer.

pub(crate) mod acosf;
mod atan2_f64;
pub(crate) mod expf;
mod sin_f64;
pub(crate) mod sincosf;

pub(crate) use atan2_f64::atan2_f64;
pub(crate) use sin_f64::sin_f64;

/// Correctly rounded cosine from the ported binary64 sine (`sin(pi/2 - x)`).
pub(crate) fn cos_f64(x: f64) -> f64 {
    sin_f64(std::f64::consts::FRAC_PI_2 - x)
}
