//! Normal `TimeMachine::stop_times` and M73 C postprocessing.
//! GCodeProcessor.cpp:576-579,1098-1101,1260-1293,5715.

use super::time::minutes;
use crate::SliceError;

struct StopTime {
    g1_id: usize,
    elapsed: f32,
}

#[derive(Default)]
pub(super) struct StopTimes {
    stops: Vec<StopTime>,
}

impl StopTimes {
    pub(super) fn register(&mut self, g1_id: usize) {
        self.stops.push(StopTime {
            g1_id,
            elapsed: 0.0,
        });
    }

    // Observe the existing eligible cache snapshot; do not calculate time.
    // lower_bound updates only the first stop with a repeated G1 ID (:576).
    pub(super) fn record(&mut self, id: usize, elapsed: f32) {
        let index = self.stops.partition_point(|stop| stop.g1_id < id);
        if let Some(stop) = self.stops.get_mut(index)
            && stop.g1_id == id
        {
            stop.elapsed = elapsed;
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.stops.is_empty()
    }

    pub(super) fn exporter(
        &self,
        total: f64,
        nonfinite: SliceError,
    ) -> Result<StopExport<'_>, SliceError> {
        Ok(StopExport {
            stops: &self.stops,
            last: minutes(total).map_err(|()| nonfinite.clone())?,
            nonfinite,
        })
    }
}

pub(super) struct StopExport<'a> {
    stops: &'a [StopTime],
    last: u64,
    nonfinite: SliceError,
}

impl StopExport<'_> {
    pub(super) fn initial(&mut self, emit_integer: bool) -> Result<Option<String>, SliceError> {
        let Some(first) = self.stops.first() else {
            return Ok(None);
        };
        self.last = minutes(f64::from(first.elapsed)).map_err(|()| self.nonfinite.clone())?;
        Ok(emit_integer.then(|| format!("M73 C{}\n", self.last)))
    }

    pub(super) fn progress(
        &mut self,
        elapsed: f32,
        next: Option<f32>,
        emit_integer: bool,
    ) -> Result<Option<String>, SliceError> {
        let index = self.upper_bound(elapsed);
        let Some(stop) = self.stops.get(index) else {
            return Ok(None);
        };
        let remaining = stop.elapsed - elapsed;
        let to_export = minutes(f64::from(remaining)).map_err(|()| self.nonfinite.clone())?;
        if self.last == to_export {
            return Ok(None);
        }
        if to_export == 0 {
            let is_last = match next {
                None => true,
                Some(next) => {
                    // GCodeProcessor.cpp:1495-1497 compares the two-decimal strings
                    // after parsing; compare their signs/zero forms without parsing.
                    let remaining = fraction(remaining);
                    self.upper_bound(next) != index
                        || remaining != "0.00"
                            && remaining != "-0.00"
                            && !remaining.starts_with('-')
                            && matches!(fraction(stop.elapsed - next).as_str(), "0.00" | "-0.00")
                }
            };
            if !is_last {
                return Ok(None);
            }
            if index + 1 != self.stops.len() {
                // The fractional formatter bypasses disable_m73 (:1242-1246, :1504).
                self.last = to_export;
                return Ok(Some(format!("M73 C{}\n", fraction(remaining))));
            }
        }
        self.last = to_export;
        Ok(emit_integer.then(|| format!("M73 C{to_export}\n")))
    }

    // Preserve std::upper_bound's traversal: a SYNC-flushed registration may
    // retain zero even after earlier positive stops. Do not sort/fill it.
    fn upper_bound(&self, elapsed: f32) -> usize {
        let mut first = 0;
        let mut count = self.stops.len();
        while count != 0 {
            let step = count / 2;
            let middle = first + step;
            if elapsed < self.stops[middle].elapsed {
                count = step;
            } else {
                first = middle + 1;
                count -= step + 1;
            }
        }
        first
    }
}

fn fraction(seconds: f32) -> String {
    format!("{:.2}", seconds / 60.0_f32)
}
