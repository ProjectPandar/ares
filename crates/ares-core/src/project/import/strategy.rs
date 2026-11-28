use std::ops::BitOr;

/// Archive request bits from `Format/ProjectStrategy.hpp`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LoadStrategy(u32);

impl LoadStrategy {
    pub const DEFAULT: Self = Self(0);
    pub const ADD_DEFAULT_INSTANCES: Self = Self(1);
    pub const CHECK_VERSION: Self = Self(2);
    pub const LOAD_MODEL: Self = Self(4);
    pub const LOAD_CONFIG: Self = Self(8);
    pub const LOAD_AUXILIARY: Self = Self(16);
    pub const SILENCE: Self = Self(32);
    pub const IMPERIAL_UNITS: Self = Self(64);
    pub const RESTORE: Self = Self(
        0x10000
            | Self::LOAD_MODEL.0
            | Self::LOAD_CONFIG.0
            | Self::LOAD_AUXILIARY.0
            | Self::SILENCE.0,
    );

    pub const fn from_bits_retain(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for LoadStrategy {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}
