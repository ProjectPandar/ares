//! Grisu2 double formatting matching nlohmann::detail::to_chars.

const K_ALPHA: i32 = -60;
const K_GAMMA: i32 = -32;
const MIN_EXP: i32 = -4;
const MAX_EXP: i32 = 15;
const MAX_DIGITS: usize = 32;

#[derive(Clone, Copy)]
struct DiyFp {
    f: u64,
    e: i32,
}

impl DiyFp {
    const fn new(f: u64, e: i32) -> Self {
        Self { f, e }
    }

    fn sub(self, other: Self) -> Self {
        debug_assert!(self.e == other.e);
        debug_assert!(self.f >= other.f);
        Self::new(self.f - other.f, self.e)
    }

    fn mul(self, other: Self) -> Self {
        let u_lo = self.f & 0xffff_ffff;
        let u_hi = self.f >> 32;
        let v_lo = other.f & 0xffff_ffff;
        let v_hi = other.f >> 32;
        let p0 = u_lo.wrapping_mul(v_lo);
        let p1 = u_lo.wrapping_mul(v_hi);
        let p2 = u_hi.wrapping_mul(v_lo);
        let p3 = u_hi.wrapping_mul(v_hi);
        let p0_hi = p0 >> 32;
        let p1_lo = p1 & 0xffff_ffff;
        let p1_hi = p1 >> 32;
        let p2_lo = p2 & 0xffff_ffff;
        let p2_hi = p2 >> 32;
        let mut q = p0_hi.wrapping_add(p1_lo).wrapping_add(p2_lo);
        q = q.wrapping_add(1u64 << 31);
        let h = p3
            .wrapping_add(p2_hi)
            .wrapping_add(p1_hi)
            .wrapping_add(q >> 32);
        Self::new(h, self.e + other.e + 64)
    }

    fn normalize(mut self) -> Self {
        debug_assert!(self.f != 0);
        while (self.f >> 63) == 0 {
            self.f <<= 1;
            self.e -= 1;
        }
        self
    }

    fn normalize_to(self, target_exponent: i32) -> Self {
        let delta = self.e - target_exponent;
        debug_assert!((0..64).contains(&delta));
        let shift = delta as u32;
        debug_assert!(((self.f << shift) >> shift) == self.f);
        Self::new(self.f << shift, target_exponent)
    }
}

struct Boundaries {
    w: DiyFp,
    minus: DiyFp,
    plus: DiyFp,
}

fn compute_boundaries(value: f64) -> Boundaries {
    debug_assert!(value.is_finite() && value > 0.0);
    const PRECISION: u32 = 53;
    const BIAS: i32 = 1024 - 1 + (PRECISION as i32 - 1);
    const MIN_EXPONENT: i32 = 1 - BIAS;
    const HIDDEN_BIT: u64 = 1 << (PRECISION - 1);
    let bits = value.to_bits();
    let e = bits >> (PRECISION - 1);
    let f = bits & (HIDDEN_BIT - 1);
    let v = if e == 0 {
        DiyFp::new(f, MIN_EXPONENT)
    } else {
        DiyFp::new(f + HIDDEN_BIT, e as i32 - BIAS)
    };
    let lower_boundary_is_closer = f == 0 && e > 1;
    let m_plus = DiyFp::new(2 * v.f + 1, v.e - 1);
    let m_minus = if lower_boundary_is_closer {
        DiyFp::new(4 * v.f - 1, v.e - 2)
    } else {
        DiyFp::new(2 * v.f - 1, v.e - 1)
    };
    let w_plus = m_plus.normalize();
    let w_minus = m_minus.normalize_to(w_plus.e);
    Boundaries {
        w: v.normalize(),
        minus: w_minus,
        plus: w_plus,
    }
}

const CACHED_POWERS: [(u64, i32, i32); 79] = [
    (0xAB70FE17C79AC6CA, -1060, -300),
    (0xFF77B1FCBEBCDC4F, -1034, -292),
    (0xBE5691EF416BD60C, -1007, -284),
    (0x8DD01FAD907FFC3C, -980, -276),
    (0xD3515C2831559A83, -954, -268),
    (0x9D71AC8FADA6C9B5, -927, -260),
    (0xEA9C227723EE8BCB, -901, -252),
    (0xAECC49914078536D, -874, -244),
    (0x823C12795DB6CE57, -847, -236),
    (0xC21094364DFB5637, -821, -228),
    (0x9096EA6F3848984F, -794, -220),
    (0xD77485CB25823AC7, -768, -212),
    (0xA086CFCD97BF97F4, -741, -204),
    (0xEF340A98172AACE5, -715, -196),
    (0xB23867FB2A35B28E, -688, -188),
    (0x84C8D4DFD2C63F3B, -661, -180),
    (0xC5DD44271AD3CDBA, -635, -172),
    (0x936B9FCEBB25C996, -608, -164),
    (0xDBAC6C247D62A584, -582, -156),
    (0xA3AB66580D5FDAF6, -555, -148),
    (0xF3E2F893DEC3F126, -529, -140),
    (0xB5B5ADA8AAFF80B8, -502, -132),
    (0x87625F056C7C4A8B, -475, -124),
    (0xC9BCFF6034C13053, -449, -116),
    (0x964E858C91BA2655, -422, -108),
    (0xDFF9772470297EBD, -396, -100),
    (0xA6DFBD9FB8E5B88F, -369, -92),
    (0xF8A95FCF88747D94, -343, -84),
    (0xB94470938FA89BCF, -316, -76),
    (0x8A08F0F8BF0F156B, -289, -68),
    (0xCDB02555653131B6, -263, -60),
    (0x993FE2C6D07B7FAC, -236, -52),
    (0xE45C10C42A2B3B06, -210, -44),
    (0xAA242499697392D3, -183, -36),
    (0xFD87B5F28300CA0E, -157, -28),
    (0xBCE5086492111AEB, -130, -20),
    (0x8CBCCC096F5088CC, -103, -12),
    (0xD1B71758E219652C, -77, -4),
    (0x9C40000000000000, -50, 4),
    (0xE8D4A51000000000, -24, 12),
    (0xAD78EBC5AC620000, 3, 20),
    (0x813F3978F8940984, 30, 28),
    (0xC097CE7BC90715B3, 56, 36),
    (0x8F7E32CE7BEA5C70, 83, 44),
    (0xD5D238A4ABE98068, 109, 52),
    (0x9F4F2726179A2245, 136, 60),
    (0xED63A231D4C4FB27, 162, 68),
    (0xB0DE65388CC8ADA8, 189, 76),
    (0x83C7088E1AAB65DB, 216, 84),
    (0xC45D1DF942711D9A, 242, 92),
    (0x924D692CA61BE758, 269, 100),
    (0xDA01EE641A708DEA, 295, 108),
    (0xA26DA3999AEF774A, 322, 116),
    (0xF209787BB47D6B85, 348, 124),
    (0xB454E4A179DD1877, 375, 132),
    (0x865B86925B9BC5C2, 402, 140),
    (0xC83553C5C8965D3D, 428, 148),
    (0x952AB45CFA97A0B3, 455, 156),
    (0xDE469FBD99A05FE3, 481, 164),
    (0xA59BC234DB398C25, 508, 172),
    (0xF6C69A72A3989F5C, 534, 180),
    (0xB7DCBF5354E9BECE, 561, 188),
    (0x88FCF317F22241E2, 588, 196),
    (0xCC20CE9BD35C78A5, 614, 204),
    (0x98165AF37B2153DF, 641, 212),
    (0xE2A0B5DC971F303A, 667, 220),
    (0xA8D9D1535CE3B396, 694, 228),
    (0xFB9B7CD9A4A7443C, 720, 236),
    (0xBB764C4CA7A44410, 747, 244),
    (0x8BAB8EEFB6409C1A, 774, 252),
    (0xD01FEF10A657842C, 800, 260),
    (0x9B10A4E5E9913129, 827, 268),
    (0xE7109BFBA19C0C9D, 853, 276),
    (0xAC2820D9623BF429, 880, 284),
    (0x80444B5E7AA7CF85, 907, 292),
    (0xBF21E44003ACDD2D, 933, 300),
    (0x8E679C2F5E44FF8F, 960, 308),
    (0xD433179D9C8CB841, 986, 316),
    (0x9E19DB92B4E31BA9, 1013, 324),
];

fn cached_power_for_binary_exponent(e: i32) -> (u64, i32, i32) {
    debug_assert!((-1500..=1500).contains(&e));
    let f = K_ALPHA - e - 1;
    let k = (f * 78913) / (1 << 18) + if f > 0 { 1 } else { 0 };
    let index = (300 + k + 7) / 8;
    debug_assert!(index >= 0 && index < CACHED_POWERS.len() as i32);
    let cached = CACHED_POWERS[index as usize];
    debug_assert!(K_ALPHA <= cached.1 + e + 64 && cached.1 + e + 64 <= K_GAMMA);
    cached
}

fn find_largest_pow10(n: u32) -> (i32, u32) {
    let mut k = 1;
    let mut pow10 = 1;
    while k < 10 && n >= pow10 * 10 {
        pow10 *= 10;
        k += 1;
    }
    (k, pow10)
}

struct Rounding {
    dist: u64,
    delta: u64,
    rest: u64,
    ten_k: u64,
}

fn grisu2_round(buf: &mut [char], len: usize, rounding: Rounding) {
    let mut rest = rounding.rest;
    while rest < rounding.dist
        && rounding.delta.wrapping_sub(rest) >= rounding.ten_k
        && (rest.wrapping_add(rounding.ten_k) < rounding.dist
            || rounding.dist.wrapping_sub(rest)
                > rest
                    .wrapping_add(rounding.ten_k)
                    .wrapping_sub(rounding.dist))
    {
        buf[len - 1] = ((buf[len - 1] as u8) - 1) as char;
        rest = rest.wrapping_add(rounding.ten_k);
    }
}

struct GrisuDigits {
    buf: [char; MAX_DIGITS],
    len: usize,
    decimal_exponent: i32,
}

fn grisu2_digit_gen(out: &mut GrisuDigits, m_minus: DiyFp, w: DiyFp, m_plus: DiyFp) {
    debug_assert!(m_plus.e >= K_ALPHA && m_plus.e <= K_GAMMA);
    let delta = m_plus.sub(m_minus).f;
    let dist = m_plus.sub(w).f;
    let shift = (-m_plus.e) as u32;
    let one = DiyFp::new(1u64 << shift, m_plus.e);
    let mut p1 = (m_plus.f >> shift) as u32;
    let mut p2 = m_plus.f & (one.f - 1);
    let (k, mut pow10) = find_largest_pow10(p1);
    let mut n = k;
    while n > 0 {
        let d = p1 / pow10;
        let r = p1 % pow10;
        out.buf[out.len] = char::from(b'0' + d as u8);
        out.len += 1;
        p1 = r;
        n -= 1;
        let rest = (u64::from(p1) << shift).wrapping_add(p2);
        if rest <= delta {
            out.decimal_exponent += n;
            let ten_n = u64::from(pow10) << shift;
            grisu2_round(
                &mut out.buf,
                out.len,
                Rounding {
                    dist,
                    delta,
                    rest,
                    ten_k: ten_n,
                },
            );
            return;
        }
        pow10 /= 10;
    }
    debug_assert!(p2 > delta);
    let mut m = 0i32;
    let mut delta = delta;
    let mut dist = dist;
    loop {
        p2 = p2.wrapping_mul(10);
        let d = p2 >> shift;
        let r = p2 & (one.f - 1);
        out.buf[out.len] = char::from(b'0' + d as u8);
        out.len += 1;
        p2 = r;
        m += 1;
        delta = delta.wrapping_mul(10);
        dist = dist.wrapping_mul(10);
        if p2 <= delta {
            break;
        }
    }
    out.decimal_exponent -= m;
    grisu2_round(
        &mut out.buf,
        out.len,
        Rounding {
            dist,
            delta,
            rest: p2,
            ten_k: one.f,
        },
    );
}

fn grisu2(out: &mut GrisuDigits, m_minus: DiyFp, v: DiyFp, m_plus: DiyFp) {
    debug_assert!(m_plus.e == m_minus.e && m_plus.e == v.e);
    let (cached_f, cached_e, cached_k) = cached_power_for_binary_exponent(m_plus.e);
    let c_minus_k = DiyFp::new(cached_f, cached_e);
    let w = v.mul(c_minus_k);
    let w_minus = m_minus.mul(c_minus_k);
    let w_plus = m_plus.mul(c_minus_k);
    let m_minus = DiyFp::new(w_minus.f.wrapping_add(1), w_minus.e);
    let m_plus = DiyFp::new(w_plus.f.wrapping_sub(1), w_plus.e);
    out.decimal_exponent = -cached_k;
    grisu2_digit_gen(out, m_minus, w, m_plus);
}

fn append_exponent(e: i32) -> String {
    debug_assert!(e > -1000 && e < 1000);
    let mut out = String::new();
    if e < 0 {
        out.push('-');
    } else {
        out.push('+');
    }
    let magnitude = e.unsigned_abs();
    if magnitude < 10 {
        out.push('0');
    }
    out.push_str(&magnitude.to_string());
    out
}

fn format_buffer(out: &GrisuDigits) -> String {
    let k = out.len as i32;
    let n = k + out.decimal_exponent;
    let digits = &out.buf[..out.len];
    let mut result = String::new();
    if k <= n && n <= MAX_EXP {
        result.extend(digits.iter().copied());
        for _ in k..n {
            result.push('0');
        }
        result.push_str(".0");
        return result;
    }
    if 0 < n && n <= MAX_EXP {
        let n = n as usize;
        result.extend(digits[..n].iter().copied());
        result.push('.');
        result.extend(digits[n..].iter().copied());
        return result;
    }
    if MIN_EXP < n && n <= 0 {
        result.push_str("0.");
        for _ in 0..-n {
            result.push('0');
        }
        result.extend(digits.iter().copied());
        return result;
    }
    result.push(digits[0]);
    if k > 1 {
        result.push('.');
        result.extend(digits[1..].iter().copied());
    }
    result.push('e');
    result.push_str(&append_exponent(n - 1));
    result
}

pub(super) fn format_f64(value: f64) -> String {
    debug_assert!(value.is_finite());
    let mut result = String::new();
    if value.is_sign_negative() {
        result.push('-');
    }
    let value = value.abs();
    if value == 0.0 {
        result.push_str("0.0");
        return result;
    }
    let boundaries = compute_boundaries(value);
    let mut out = GrisuDigits {
        buf: ['0'; MAX_DIGITS],
        len: 0,
        decimal_exponent: 0,
    };
    grisu2(&mut out, boundaries.minus, boundaries.w, boundaries.plus);
    result.push_str(&format_buffer(&out));
    result
}
