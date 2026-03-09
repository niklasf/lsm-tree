// Copyright (c) 2024-present, fjall-rs
// This source code is licensed under both the Apache 2.0 and MIT License
// (found in the LICENSE-* files in the repository)

const BIT_MASK: u8 = 0b1000_0000_u8;

/// Fixed-size bit array reader
#[derive(Debug)]
pub struct BitArrayReader<'a>(&'a [u8]);

impl<'a> BitArrayReader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        BitArrayReader(bytes)
    }

    pub fn bytes(&self) -> &[u8] {
        self.0
    }

    pub fn is_bit_enabled(&self, idx: usize) -> bool {
        let byte_idx = idx / 8;
        let bit_idx = idx % 8;
        self.0[byte_idx] & (BIT_MASK >> bit_idx) != 0
    }
}

/// Fixed-size bit array writer
pub struct BitArrayWriter<'a>(&'a mut [u8]);

impl<'a> BitArrayWriter<'a> {
    pub fn new(bytes: &'a mut [u8]) -> Self {
        BitArrayWriter(bytes)
    }

    pub fn enable_bit(&mut self, idx: usize) {
        let byte_idx = idx / 8;
        let bit_idx = idx % 8;
        self.0[byte_idx] |= BIT_MASK >> bit_idx;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use test_log::test;

    #[test]
    fn bit_array_stable_format() {
        let mut bytes = [0u8; 2];

        BitArrayWriter::new(&mut bytes).enable_bit(0);
        assert_eq!([0b1000_0000, 0b0000_0000], bytes);

        BitArrayWriter::new(&mut bytes).enable_bit(7);
        assert_eq!([0b1000_0001, 0b0000_0000], bytes);

        BitArrayWriter::new(&mut bytes).enable_bit(8);
        assert_eq!([0b1000_0001, 0b1000_0000], bytes);
    }

    #[test]
    fn test_bit_array_roundtrip() {
        const ORIGINAL: [u8; 7] = [1, 2, 0, 192, 13, 12, 42];
        let reader = BitArrayReader(&ORIGINAL);

        let mut roundtripped = [0; ORIGINAL.len()];
        let mut writer = BitArrayWriter::new(&mut roundtripped);

        for idx in 0..ORIGINAL.len() * 8 {
            if reader.is_bit_enabled(idx) {
                writer.enable_bit(idx);
            }
        }

        assert_eq!(ORIGINAL, roundtripped);
    }
}
