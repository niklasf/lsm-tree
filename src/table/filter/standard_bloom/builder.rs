// Copyright (c) 2024-present, fjall-rs
// This source code is licensed under both the Apache 2.0 and MIT License
// (found in the LICENSE-* files in the repository)

use super::super::bit_array::Builder as BitArrayBuilder;
use crate::{file::MAGIC_BYTES, table::filter::FilterType};
use byteorder::{LittleEndian, WriteBytesExt};
use std::cmp::max;
use std::{f64::consts::LN_2, io::Write};

#[inline]
pub fn secondary_hash(h1: u64) -> u64 {
    // Taken from https://github.com/tomtomwombat/fastbloom
    h1.wrapping_mul(0x51_7c_c1_b7_27_22_0a_95)
}

#[inline]
pub fn fastrange(m: usize, hash: u64) -> usize {
    let idx = (((m as u128) * (hash as u128)) >> 64) as usize;
    assert!(idx < m);
    idx
}

#[derive(Debug, Clone)]
pub struct Builder {
    /// Header, followed by filter bits
    inner: Vec<u8>,

    /// Bit count
    pub(super) m: usize,

    /// Number of hash functions
    pub(super) k: usize,
}

impl Builder {
    const HEADER_SIZE: usize = MAGIC_BYTES.len() + 1 + 1 + 8 + 8;

    fn with_n_and_bytes(n: usize, bytes: usize) -> Self {
        assert!(bytes > 0);

        let m = bytes * 8;
        let k = max(((m as f64 / n as f64) * LN_2).round() as usize, 1);

        let mut inner = vec![0u8; Self::HEADER_SIZE + bytes];

        // Header
        let header = &mut inner[..Self::HEADER_SIZE];
        header[0..4].copy_from_slice(&MAGIC_BYTES);
        header[4] = FilterType::StandardBloom.into();
        header[5] = 0; // Hash type (unused)
        header[6..14].copy_from_slice(&(m as u64).to_le_bytes());
        header[14..22].copy_from_slice(&(k as u64).to_le_bytes());

        Self { inner, m, k }
    }

    #[must_use]
    pub fn build(self) -> Vec<u8> {
        self.inner
    }

    /// Constructs a bloom filter that can hold `n` items
    /// while maintaining a certain false positive rate `fpr`.
    #[must_use]
    pub fn with_fp_rate(n: usize, fpr: f32) -> Self {
        assert!(n > 0);

        // NOTE: Some sensible minimum
        let fpr = fpr.max(0.000_000_1);

        let m = Self::calculate_m(n, fpr);

        Self::with_n_and_bytes(n, m.div_ceil(8))
    }

    /// Constructs a bloom filter that can hold `n` items
    /// with `bpk` bits per key.
    ///
    /// 10 bits per key is a sensible default.
    #[must_use]
    pub fn with_bpk(n: usize, bpk: f32) -> Self {
        assert!(bpk > 0.0);
        assert!(n > 0);

        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "bpk tends to be in the range of 0-50, so easily fits into usize"
        )]
        let m = n * (bpk as usize);

        Self::with_n_and_bytes(n, m.div_ceil(8))
    }

    pub(crate) fn calculate_m(n: usize, fp_rate: f32) -> usize {
        use std::f32::consts::LN_2;

        #[expect(
            clippy::cast_precision_loss,
            reason = "n tends to be in the single millions at most, so f32 should be precise enough"
        )]
        let n = n as f32;
        let ln2_squared = LN_2.powi(2);

        let numerator = n * fp_rate.ln();
        let m = -(numerator / ln2_squared);

        (m.ceil() as usize).div_ceil(8) * 8
    }

    /// Adds the key to the filter.
    pub fn set_with_hash(&mut self, mut h1: u64) {
        let h2 = secondary_hash(h1);

        for _ in 0..self.k {
            let idx = fastrange(self.m, h1);
            let byte_idx = idx / 8;
            let bit_idx = idx % 8;
            self.inner[Self::HEADER_SIZE + byte_idx] |= 1 << bit_idx;

            h1 = h1.rotate_left(5).wrapping_add(h2);
        }
    }

    /// Gets the hash of a key.
    #[must_use]
    pub fn get_hash(key: &[u8]) -> u64 {
        crate::hash::hash64(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use test_log::test;

    #[test]
    fn bloom_calculate_m() {
        assert_eq!(9_592, Builder::calculate_m(1_000, 0.01));
        assert_eq!(4_800, Builder::calculate_m(1_000, 0.1));
        assert_eq!(4_792_536, Builder::calculate_m(1_000_000, 0.1));
    }
}
