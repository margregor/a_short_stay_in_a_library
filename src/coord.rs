use crate::prng::SeededRng;
use std::io::{self, Read, Write};

/// Number of 64-bit limbs per axis, plus a top base-5 digit (`0..4`), giving modulus
/// M = 5 × 2^4,309,888 per axis.
/// - Strictly exceeds the entire 95-character Library of Babel:
///   1,280 × (5 × 2^4,309,888)^2 = 32,000 × 2^8,619,776 > 95^1,312,000 (≈ 2^8,619,650.6).
/// - Exactly divisible by BOTH 5 (seamless kiosk spacing across 0 <-> M-1 wrap)
///   AND 2^64 / CHUNK_SIZE=4 / MACRO_FLOORS=16 (seamless chunk indexing across wrap).
/// - Fixed static size: 538,737 bytes (~526 KB) per axis — never grows, never overflows.
pub const AXIS_LIMBS: usize = 67_342;
#[cfg(not(target_arch = "wasm32"))]
pub const AXIS_BYTE_LEN: usize = AXIS_LIMBS * 8 + 1;

#[derive(Clone, PartialEq, Eq)]
pub struct LibraryAxis {
    limbs: Box<[u64; AXIS_LIMBS]>,
    /// Most-significant mixed-radix digit in 0..5 so the axis wraps modulo 5 × 2^3,186,880.
    top_mod5: u8,
    /// Exact value modulo 5, maintained in O(1) for Kiosk gallery spacing (every 5th gallery).
    mod5: u8,
}

impl std::fmt::Debug for LibraryAxis {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LibraryAxis({})", self.format_preview())
    }
}

impl Default for LibraryAxis {
    fn default() -> Self {
        Self::zero()
    }
}

impl LibraryAxis {
    pub fn zero() -> Self {
        Self {
            limbs: vec![0u64; AXIS_LIMBS].into_boxed_slice().try_into().unwrap(),
            top_mod5: 0,
            mod5: 0,
        }
    }

    /// Maximum valid coordinate: M - 1 = (5 × 2^3,186,880) - 1.
    /// Has mod5 == 4 and in_chunk_offset == 3 (the top/south boundary of the final 4-unit chunk).
    pub fn max_value() -> Self {
        Self {
            limbs: vec![u64::MAX; AXIS_LIMBS].into_boxed_slice().try_into().unwrap(),
            top_mod5: 4,
            mod5: 4,
        }
    }

    /// Deep interior midpoint near M / 2 (~2.5 × 2^3,186,880), aligned to a Kiosk (mod5 == 0).
    pub fn midpoint_kiosk() -> Self {
        let mut raw = vec![0u64; AXIS_LIMBS];
        raw[AXIS_LIMBS - 1] = 1u64 << 63;
        let boxed: Box<[u64; AXIS_LIMBS]> = raw.into_boxed_slice().try_into().unwrap();
        let top_mod5 = 2u8;
        let mod5 = compute_mod5(&boxed, top_mod5);
        let mut axis = Self {
            limbs: boxed,
            top_mod5,
            mod5,
        };
        // Shift by 0..4 so mod5 == 0 (a Kiosk gallery with stairs, Return Slot & sleeping room).
        let rem = (5 - axis.mod5) % 5;
        if rem > 0 {
            axis.add_i64(rem as i64);
        }
        axis
    }

    /// O(1) fast-path check returning exact distance from 0 if within u64 range, else None.
    #[inline]
    pub fn dist_from_min(&self) -> Option<u64> {
        if self.top_mod5 != 0 || self.limbs[1] != 0 || self.limbs[AXIS_LIMBS - 1] != 0 {
            return None;
        }
        if self.limbs[2..AXIS_LIMBS - 1].iter().all(|&l| l == 0) {
            Some(self.limbs[0])
        } else {
            None
        }
    }

    /// O(1) fast-path check returning exact distance from MAX if within u64 range, else None.
    #[inline]
    pub fn dist_from_max(&self) -> Option<u64> {
        if self.top_mod5 != 4
            || self.limbs[1] != u64::MAX
            || self.limbs[AXIS_LIMBS - 1] != u64::MAX
        {
            return None;
        }
        if self.limbs[2..AXIS_LIMBS - 1].iter().all(|&l| l == u64::MAX) {
            Some(u64::MAX - self.limbs[0])
        } else {
            None
        }
    }

    #[inline]
    pub fn is_min(&self) -> bool {
        self.limbs[0] == 0 && self.dist_from_min() == Some(0)
    }

    #[inline]
    pub fn is_max(&self) -> bool {
        self.limbs[0] == u64::MAX && self.dist_from_max() == Some(0)
    }

    /// Returns true if `self + delta` stays strictly inside `[0, MAX]` without wrapping.
    #[inline]
    pub fn is_valid_offset(&self, delta: i64) -> bool {
        if delta > 0 {
            if let Some(d) = self.dist_from_max() {
                return (delta as u64) <= d;
            }
            true
        } else if delta < 0 {
            if let Some(d) = self.dist_from_min() {
                return delta.unsigned_abs() <= d;
            }
            true
        } else {
            true
        }
    }

    /// Adds a signed 64-bit delta clamped strictly to `[0, MAX]` (never wraps across boundaries).
    /// Returns the actual signed delta applied.
    pub fn saturating_add_i64(&mut self, delta: i64) -> i64 {
        if delta > 0 {
            if let Some(d) = self.dist_from_max() {
                let actual = (delta as u64).min(d) as i64;
                self.add_i64(actual);
                return actual;
            }
        } else if delta < 0 {
            if let Some(d) = self.dist_from_min() {
                let actual = -(delta.unsigned_abs().min(d) as i64);
                self.add_i64(actual);
                return actual;
            }
        }
        self.add_i64(delta);
        delta
    }

    #[cfg(any(debug_assertions, test))]
    pub fn checked_with_offset(&self, delta: i64) -> Option<Self> {
        if !self.is_valid_offset(delta) {
            return None;
        }
        Some(self.with_offset(delta))
    }

    pub fn from_seed_full_entropy(rng: &mut SeededRng) -> Self {
        let mut raw = vec![0u64; AXIS_LIMBS];
        for limb in &mut raw {
            let hi = rng.next_u32() as u64;
            let lo = rng.next_u32() as u64;
            *limb = (hi << 32) | lo;
        }
        let boxed: Box<[u64; AXIS_LIMBS]> = raw.into_boxed_slice().try_into().unwrap();
        let top_mod5 = rng.uniform(5) as u8;
        let mod5 = compute_mod5(&boxed, top_mod5);
        Self {
            limbs: boxed,
            top_mod5,
            mod5,
        }
    }

    /// Adds a signed 64-bit delta with exact full-width wrapping arithmetic over 5 × 2^3,186,880.
    /// O(1) in the non-carry common case, and preserves `mod 5` and `mod 4` seamlessly on wrap!
    pub fn add_i64(&mut self, delta: i64) {
        if delta == 0 {
            return;
        }
        if delta > 0 {
            let mut carry = delta as u64;
            let mut i = 0;
            while carry > 0 && i < AXIS_LIMBS {
                let (sum, overflow) = self.limbs[i].overflowing_add(carry);
                self.limbs[i] = sum;
                carry = u64::from(overflow);
                i += 1;
            }
            if carry > 0 {
                self.top_mod5 = (self.top_mod5 + 1) % 5;
            }
        } else {
            let mut borrow = delta.unsigned_abs();
            let mut i = 0;
            while borrow > 0 && i < AXIS_LIMBS {
                let (diff, underflow) = self.limbs[i].overflowing_sub(borrow);
                self.limbs[i] = diff;
                borrow = u64::from(underflow);
                i += 1;
            }
            if borrow > 0 {
                self.top_mod5 = (self.top_mod5 + 4) % 5;
            }
        }

        // Because M = 5 × 2^3,186,880 is an exact multiple of 5, mod5 always steps cleanly!
        let d5 = delta.rem_euclid(5) as u8;
        self.mod5 = (self.mod5 + d5) % 5;
    }

    pub fn with_offset(&self, delta: i64) -> Self {
        let mut copy = self.clone();
        copy.add_i64(delta);
        copy
    }

    #[inline]
    pub fn mod5(&self) -> u8 {
        self.mod5
    }

    #[inline]
    pub fn is_kiosk(&self) -> bool {
        self.mod5 == 0
    }

    #[inline]
    pub fn low64(&self) -> u64 {
        self.limbs[0]
    }

    /// Exact low 64 bits of (self >> 2), i.e., chunk index for CHUNK_SIZE = 4.
    /// Unique across any 2^64-chunk span around the player!
    #[inline]
    pub fn chunk_low64(&self) -> u64 {
        (self.limbs[0] >> 2) | (self.limbs[1] << 62)
    }

    /// Exact offset within the 4-unit chunk (0..3).
    #[inline]
    pub fn in_chunk_offset(&self) -> u8 {
        (self.limbs[0] & 3) as u8
    }

    /// Computes exact signed i64 difference `(self - origin)` if within i64 range,
    /// handling wrapping across 0 <-> (5 × 2^3,186,880) - 1 cleanly.
    pub fn signed_diff_from(&self, origin: &LibraryAxis) -> Option<i64> {
        let raw_diff = self.limbs[0].wrapping_sub(origin.limbs[0]) as i64;
        // Verify exact match by checking whether origin + raw_diff == self (without allocating!)
        let mut carry_or_borrow: u64 = if raw_diff >= 0 {
            u64::from(origin.limbs[0].overflowing_add(raw_diff as u64).1)
        } else {
            u64::from(origin.limbs[0].overflowing_sub(raw_diff.unsigned_abs()).1)
        };

        if raw_diff >= 0 {
            for i in 1..AXIS_LIMBS {
                let (expected, ov) = origin.limbs[i].overflowing_add(carry_or_borrow);
                if self.limbs[i] != expected {
                    return None;
                }
                carry_or_borrow = u64::from(ov);
            }
            if (origin.top_mod5 + carry_or_borrow as u8) % 5 != self.top_mod5 {
                return None;
            }
        } else {
            for i in 1..AXIS_LIMBS {
                let (expected, uf) = origin.limbs[i].overflowing_sub(carry_or_borrow);
                if self.limbs[i] != expected {
                    return None;
                }
                carry_or_borrow = u64::from(uf);
            }
            if (origin.top_mod5 + 5 - carry_or_borrow as u8) % 5 != self.top_mod5 {
                return None;
            }
        }
        Some(raw_diff)
    }

    /// Fast 128-bit digest of all 49,795 limbs + top_mod5 (runs only when opening/turning a page).
    pub fn digest_128(&self) -> [u64; 2] {
        let mut h1: u64 = 0x9e37_79b9_7f4a_7c15 ^ (self.top_mod5 as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
        let mut h2: u64 = 0xbf58_476d_1ce4_e5b9 ^ (self.top_mod5 as u64);
        for &limb in self.limbs.iter() {
            h1 ^= limb;
            h1 = h1.wrapping_mul(0x94d0_49bb_1331_11eb).rotate_left(27);
            h2 ^= limb.wrapping_add(h1);
            h2 = h2.wrapping_mul(0x2545_f491_4f6c_dd1d).rotate_left(31);
        }
        [h1, h2]
    }

    /// Compact hex preview for spoiler/debug oracle display (never shown on HUD).
    pub fn format_preview(&self) -> String {
        format!(
            "0x{:x}_{:016x}...{:016x} (3.18M-bit)",
            self.top_mod5,
            self.limbs[AXIS_LIMBS - 1],
            self.limbs[0]
        )
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn write_bytes<W: Write>(&self, w: &mut W) -> io::Result<()> {
        for &limb in self.limbs.iter() {
            w.write_all(&limb.to_le_bytes())?;
        }
        w.write_all(&[self.top_mod5])?;
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_bytes<R: Read>(r: &mut R) -> io::Result<Self> {
        let mut raw = vec![0u64; AXIS_LIMBS];
        let mut buf = [0u8; 8];
        for limb in &mut raw {
            r.read_exact(&mut buf)?;
            *limb = u64::from_le_bytes(buf);
        }
        let mut top_buf = [0u8; 1];
        r.read_exact(&mut top_buf)?;
        let top_mod5 = top_buf[0] % 5;
        let boxed: Box<[u64; AXIS_LIMBS]> = raw.into_boxed_slice().try_into().unwrap();
        let mod5 = compute_mod5(&boxed, top_mod5);
        Ok(Self {
            limbs: boxed,
            top_mod5,
            mod5,
        })
    }

    /// Compact run-length encoding for browser localStorage persistence (keeps typical saves <2 KB).
    #[cfg(target_arch = "wasm32")]
    pub fn write_rle_bytes<W: Write>(&self, w: &mut W) -> io::Result<()> {
        w.write_all(&[self.top_mod5])?;
        let mut i = 0usize;
        while i < AXIS_LIMBS {
            let val = self.limbs[i];
            let mut run = 1u32;
            while i + (run as usize) < AXIS_LIMBS && self.limbs[i + (run as usize)] == val {
                run += 1;
            }
            w.write_all(&run.to_le_bytes())?;
            w.write_all(&val.to_le_bytes())?;
            i += run as usize;
        }
        Ok(())
    }

    #[cfg(target_arch = "wasm32")]
    pub fn read_rle_bytes<R: Read>(r: &mut R) -> io::Result<Self> {
        let mut top_buf = [0u8; 1];
        r.read_exact(&mut top_buf)?;
        let top_mod5 = top_buf[0] % 5;

        let mut raw = vec![0u64; AXIS_LIMBS];
        let mut idx = 0usize;
        let mut run_b = [0u8; 4];
        let mut val_b = [0u8; 8];
        while idx < AXIS_LIMBS {
            r.read_exact(&mut run_b)?;
            r.read_exact(&mut val_b)?;
            let run = u32::from_le_bytes(run_b) as usize;
            let val = u64::from_le_bytes(val_b);
            if run == 0 || idx + run > AXIS_LIMBS {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "bad RLE run"));
            }
            for k in 0..run {
                raw[idx + k] = val;
            }
            idx += run;
        }
        let boxed: Box<[u64; AXIS_LIMBS]> = raw.into_boxed_slice().try_into().unwrap();
        let mod5 = compute_mod5(&boxed, top_mod5);
        Ok(Self {
            limbs: boxed,
            top_mod5,
            mod5,
        })
    }
}

/// Because 2^64 ≡ 1 (mod 5) and 2^3,186,880 ≡ 1 (mod 5), the exact value modulo 5 of
/// `top_mod5 * 2^3,186,880 + sum(limbs[i] * 2^(64i))` is `(top_mod5 + sum(limbs mod 5)) mod 5`.
fn compute_mod5(limbs: &[u64; AXIS_LIMBS], top_mod5: u8) -> u8 {
    let mut acc: u64 = top_mod5 as u64;
    for &l in limbs.iter() {
        acc += l % 5;
        if acc >= 5_000_000_000 {
            acc %= 5;
        }
    }
    (acc % 5) as u8
}
