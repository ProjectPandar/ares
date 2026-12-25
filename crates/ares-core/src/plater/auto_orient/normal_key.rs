use crate::geometry::GccHashKey;

/// `VecHash` (`Orient.cpp:125-129`) over exact float components.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct NormalKey([f32; 3]);

impl NormalKey {
    pub(super) fn quantized(normal: [f32; 3]) -> Self {
        Self(normal.map(|value| (value * 1000.0).floor() / 1000.0))
    }

    pub(super) fn raw(value: [f32; 3]) -> Self {
        Self(value)
    }
}

impl GccHashKey for NormalKey {
    fn gcc_hash(&self) -> u64 {
        let component = |value: f32| (value * 100. + 100.) as i32 as i64 as u64;
        component(self.0[0])
            .wrapping_add(component(self.0[1]).wrapping_mul(101))
            .wrapping_add(component(self.0[2]).wrapping_mul(10221))
    }
}
