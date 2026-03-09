// Copyright (c) 2024-present, fjall-rs
// This source code is licensed under both the Apache 2.0 and MIT License
// (found in the LICENSE-* files in the repository)

use crate::{
    file::MAGIC_BYTES,
    table::filter::{bit_array::BitArrayWriter, FilterType},
};

pub fn secondary_hash(h1: u64) -> u64 {
    // Taken from https://github.com/tomtomwombat/fastbloom
    h1.wrapping_shr(32).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95)
}

#[derive(Debug)]
pub struct Builder {
    /// Header followed by raw filter bytes
    serialized: Vec<u8>,

    /// Bit count
    pub(super) m: usize,

    /// Number of hash functions
    pub(super) k: usize,
}

impl Builder {
    const HEADER_SIZE: usize = 4 + 1 + 1 + 8 + 8;

    fn with_n_and_bytes(n: usize, bytes: usize) -> Self {
        use std::f32::consts::LN_2;

        assert!(n > 0);
        assert!(bytes > 0);

        let m = bytes * 8;
        let k = ((m as f32 / n as f32 * LN_2) as usize).max(1);

        let mut serialized = vec![0u8; Self::HEADER_SIZE + bytes];

        // Prepare header
        serialized[0..4].copy_from_slice(&MAGIC_BYTES);
        serialized[4] = FilterType::StandardBloom.into();
        serialized[5] = 0; // Hash type (unused)
        serialized[6..14].copy_from_slice(&(m as u64).to_le_bytes());
        serialized[14..Self::HEADER_SIZE].copy_from_slice(&(k as u64).to_le_bytes());

        Self { serialized, m, k }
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

        // NOTE: Round up to next byte
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "m already fits, and because we divide, it should definitely fit into usize"
        )]
        let result = ((m / 8.0).ceil() * 8.0) as usize;
        result
    }

    /// Adds the keys to the filter.
    pub fn finish(mut self, hashes: &[u64]) -> Vec<u8> {
        let mut bit_array = BitArrayWriter::new(&mut self.serialized[Self::HEADER_SIZE..]);

        for h1 in hashes {
            let mut h1 = *h1;
            let mut h2 = secondary_hash(h1);

            for i in 1..=(self.k as u64) {
                let idx = h1 % (self.m as u64);

                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "filters in a single table tend to be a couple of megabytes of data at most, so easily fits into usize"
                )]
                bit_array.enable_bit(idx as usize);

                h1 = h1.wrapping_add(h2);
                h2 = h2.wrapping_mul(i);
            }
        }

        self.serialized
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
