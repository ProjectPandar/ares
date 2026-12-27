pub(crate) type Coord = i64;

const NORMAL_SCALE: f64 = 0.000_001;
const MIN_COORD_QUOTIENT: f64 = i64::MIN as f64;
const MAX_COORD_QUOTIENT_EXCLUSIVE: f64 = -MIN_COORD_QUOTIENT;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CoordinateScale {
    Normal,
}

impl CoordinateScale {
    pub(crate) const fn factor(self) -> f64 {
        match self {
            Self::Normal => NORMAL_SCALE,
        }
    }

    pub(crate) fn checked_scale(self, coordinate: f64) -> Option<Coord> {
        let quotient = coordinate / self.factor();
        if quotient.is_finite()
            && (MIN_COORD_QUOTIENT..MAX_COORD_QUOTIENT_EXCLUSIVE).contains(&quotient)
        {
            Some(quotient as Coord)
        } else {
            None
        }
    }

    /// `scaled<coord_t>(float)` (`Point.hpp:673-678`): the scale factor is
    /// converted to `float` and division happens in single precision before
    /// truncation toward zero.
    pub(crate) fn checked_scale_f32(self, coordinate: f32) -> Option<Coord> {
        let quotient = coordinate / self.factor() as f32;
        let quotient_f64 = f64::from(quotient);
        if quotient.is_finite()
            && (MIN_COORD_QUOTIENT..MAX_COORD_QUOTIENT_EXCLUSIVE).contains(&quotient_f64)
        {
            Some(quotient as Coord)
        } else {
            None
        }
    }

    /// Orca's `scale_` macro divides without rounding: offset deltas and
    /// epsilon amounts stay fractional doubles (`libslic3r.h:94-95`), e.g.
    /// `float(SCALED_EPSILON) = 0.4096` at the 4096 lattice.
    pub(crate) fn scaled_delta(self, millimeters: f64) -> f64 {
        millimeters / self.factor()
    }

    /// Like `checked_scale`, but rounding to the nearest lattice unit. Used
    /// where an mm value round-trips back to the integer it came from
    /// (`unscale(int) + offset` loses a unit to a truncating cast).
    pub(crate) fn checked_scale_rounded(self, coordinate: f64) -> Option<Coord> {
        let quotient = coordinate / self.factor();
        if quotient.is_finite()
            && (MIN_COORD_QUOTIENT..MAX_COORD_QUOTIENT_EXCLUSIVE).contains(&quotient)
        {
            Some(quotient.round() as Coord)
        } else {
            None
        }
    }

    pub(crate) fn unscale(self, coordinate: Coord) -> f64 {
        coordinate as f64 * self.factor()
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Point {
    x: Coord,
    y: Coord,
}

impl Point {
    pub const fn new(x: Coord, y: Coord) -> Self {
        Self { x, y }
    }

    pub const fn x(self) -> Coord {
        self.x
    }

    pub const fn y(self) -> Coord {
        self.y
    }

    /// `MultiPoint::symmetric_y(x_axis)` (`MultiPoint.cpp:570`): mirror X about
    /// the vertical axis `x' = 2*x_axis - x`.
    pub(crate) const fn symmetric_y(self, x_axis: Coord) -> Self {
        Self::new(2 * x_axis - self.x, self.y)
    }
}
