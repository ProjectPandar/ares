//! Processor reserved-tag vocabulary, selected by printer family
//! (`GCodeProcessor.hpp:375`, `GCode.cpp:4617-4625`). Bambu Lab printers
//! emit the BBL tag set (`; CHANGE_LAYER`, `; Z_HEIGHT:`, `; LAYER_HEIGHT:`,
//! `; FEATURE: `); every other printer emits the compatible set
//! (`;LAYER_CHANGE`, `;Z:`, `;HEIGHT:`, `;TYPE:`).

use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

pub(super) const CHANGE_LAYER: &str = "; CHANGE_LAYER";
pub(super) const LAYER_CHANGE: &str = ";LAYER_CHANGE";
pub(super) const FEATURE: &str = "; FEATURE: ";
pub(super) const TYPE: &str = ";TYPE:";

#[derive(Clone, Copy)]
pub(crate) struct Tags {
    bbl: bool,
}

impl Default for Tags {
    fn default() -> Self {
        Self { bbl: true }
    }
}

impl Tags {
    pub(crate) const fn from_bbl(bbl: bool) -> Self {
        Self { bbl }
    }

    pub(super) fn of(traversal: &PreparedPostClassicTraversal) -> Self {
        Self {
            bbl: traversal.resolved.is_bbl,
        }
    }

    pub(crate) fn layer_change(&self) -> &str {
        if self.bbl { CHANGE_LAYER } else { LAYER_CHANGE }
    }

    pub(super) fn z(&self, z: &str) -> String {
        if self.bbl {
            format!("; Z_HEIGHT: {z}")
        } else {
            format!(";Z:{z}")
        }
    }

    pub(crate) fn height(&self, height: &str) -> String {
        if self.bbl {
            format!("; LAYER_HEIGHT: {height}")
        } else {
            format!(";HEIGHT:{height}")
        }
    }

    pub(crate) fn feature(&self, feature: &str) -> String {
        if self.bbl {
            format!("{FEATURE}{feature}")
        } else {
            format!("{TYPE}{feature}")
        }
    }

    pub(super) fn custom(&self) -> String {
        self.feature("Custom")
    }

    #[inline]
    pub(super) fn push_feature_line(&self, output: &mut Vec<u8>, feature: &str) {
        output.extend_from_slice(if self.bbl {
            FEATURE.as_bytes()
        } else {
            TYPE.as_bytes()
        });
        output.extend_from_slice(feature.as_bytes());
        output.push(b'\n');
    }

    #[inline]
    pub(super) fn push_width_line(&self, output: &mut Vec<u8>, width: f64) {
        output.extend_from_slice(if self.bbl {
            b"; LINE_WIDTH: "
        } else {
            b";WIDTH:"
        });
        super::push_processor_float(output, width);
        output.push(b'\n');
    }

    #[inline]
    pub(super) fn push_height_line(&self, output: &mut Vec<u8>, height: f64) {
        output.extend_from_slice(if self.bbl {
            b"; LAYER_HEIGHT: "
        } else {
            b";HEIGHT:"
        });
        super::push_processor_float(output, height);
        output.push(b'\n');
    }

    pub(super) const fn is_bbl(&self) -> bool {
        self.bbl
    }
}
