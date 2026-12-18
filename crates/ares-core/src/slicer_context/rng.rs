const SIZE: usize = 624;
const MIDDLE: usize = 397;

#[derive(Clone, Debug)]
pub(crate) struct Mt19937 {
    state: [u32; SIZE],
    index: usize,
}

impl Default for Mt19937 {
    fn default() -> Self {
        // std::mersenne_twister_engine::default_seed.
        Self::new(5489)
    }
}

impl Mt19937 {
    pub(crate) fn new(seed: u32) -> Self {
        let mut state = [0; SIZE];
        state[0] = seed;
        for index in 1..SIZE {
            let previous = state[index - 1];
            state[index] = 1_812_433_253_u32
                .wrapping_mul(previous ^ (previous >> 30))
                .wrapping_add(index as u32);
        }
        Self { state, index: SIZE }
    }

    pub(crate) fn next_u32(&mut self) -> u32 {
        if self.index == SIZE {
            for index in 0..SIZE {
                let word = (self.state[index] & 0x8000_0000)
                    | (self.state[(index + 1) % SIZE] & 0x7fff_ffff);
                self.state[index] = self.state[(index + MIDDLE) % SIZE]
                    ^ (word >> 1)
                    ^ (0x9908_b0df & 0_u32.wrapping_sub(word & 1));
            }
            self.index = 0;
        }
        let mut word = self.state[self.index];
        self.index += 1;
        word ^= word >> 11;
        word ^= (word << 7) & 0x9d2c_5680;
        word ^= (word << 15) & 0xefc6_0000;
        word ^ (word >> 18)
    }

    /// libstdc++15 bits/uniform_int_dist.h:255-359, int32 over mt19937.
    pub(crate) fn integer(&mut self, minimum: i32, maximum: i32) -> i32 {
        let range = (maximum as u32).wrapping_sub(minimum as u32);
        if range == u32::MAX {
            return (minimum as u32).wrapping_add(self.next_u32()) as i32;
        }
        let width = range + 1;
        let mut product = u64::from(self.next_u32()) * u64::from(width);
        if (product as u32) < width {
            let threshold = width.wrapping_neg() % width;
            while (product as u32) < threshold {
                product = u64::from(self.next_u32()) * u64::from(width);
            }
        }
        (minimum as u32).wrapping_add((product >> 32) as u32) as i32
    }

    /// libstdc++15 `bits/uniform_int_dist.h:252-278` (`_S_nd<uint64_t>`)
    /// and `:318-331`: an `mt19937` engine selects the 64-bit-product
    /// downscale with the range truncated to `u32`.
    fn nd_range(&mut self, range: u32) -> u32 {
        let mut product = u64::from(self.next_u32()) * u64::from(range);
        let mut low = product as u32;
        if low < range {
            let threshold = range.wrapping_neg() % range;
            while low < threshold {
                product = u64::from(self.next_u32()) * u64::from(range);
                low = product as u32;
            }
        }
        (product >> 32) as u32
    }

    /// libstdc++15 `std::shuffle` (`bits/stl_algo.h:3734-3770`) for
    /// `mt19937`: the pairwise fast path when the engine range covers the
    /// squared element count, otherwise the per-element fallback.
    pub(crate) fn shuffle<T>(&mut self, items: &mut [T]) {
        let count = items.len();
        if count < 2 {
            return;
        }
        let urange = count as u64;
        if u64::from(u32::MAX) / urange >= urange {
            let mut index = 1_usize;
            if urange.is_multiple_of(2) {
                let position = self.nd_range(2) as usize;
                items.swap(index, position);
                index += 1;
            }
            while index != count {
                let swap_range = (index + 1) as u64;
                let draw = u64::from(self.nd_range((swap_range * (swap_range + 1)) as u32));
                items.swap(index, (draw / (swap_range + 1)) as usize);
                index += 1;
                items.swap(index, (draw % (swap_range + 1)) as usize);
                index += 1;
            }
            return;
        }
        for index in 1..count {
            let position = self.nd_range((index + 1) as u32) as usize;
            items.swap(index, position);
        }
    }

    pub(crate) fn unit(&mut self) -> f64 {
        let low = f64::from(self.next_u32());
        let high = f64::from(self.next_u32());
        let value = (low + high * 4_294_967_296.0) / 18_446_744_073_709_551_616.0;
        if value >= 1.0 {
            f64::from_bits(1.0_f64.to_bits() - 1)
        } else {
            value
        }
    }
}
