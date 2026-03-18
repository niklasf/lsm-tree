// Copyright (c) 2024-present, fjall-rs
// This source code is licensed under both the Apache 2.0 and MIT License
// (found in the LICENSE-* files in the repository)

use super::FilterWriter;
use crate::{
    checksum::ChecksummedWriter,
    config::BloomConstructionPolicy,
    table::{filter::standard_bloom::Builder, Block},
    CompressionType, UserKey,
};
use std::{fs::File, io::BufWriter};

pub struct FullFilterWriter {
    /// Key hashes for AMQ filter
    pub bloom_hash_buffer: Vec<u64>,

    bloom_policy: BloomConstructionPolicy,
}

impl FullFilterWriter {
    pub fn new(bloom_policy: BloomConstructionPolicy) -> Self {
        Self {
            bloom_hash_buffer: Vec::new(),
            bloom_policy,
        }
    }
}

impl<W: std::io::Write + std::io::Seek> FilterWriter<W> for FullFilterWriter {
    fn use_partition_size(self: Box<Self>, _: u32) -> Box<dyn FilterWriter<W>> {
        self
    }

    fn use_tli_compression(self: Box<Self>, _: CompressionType) -> Box<dyn FilterWriter<W>> {
        self
    }

    fn set_filter_policy(
        mut self: Box<Self>,
        policy: BloomConstructionPolicy,
    ) -> Box<dyn FilterWriter<W>> {
        self.bloom_policy = policy;
        self
    }

    fn register_key(&mut self, key: &UserKey) -> crate::Result<()> {
        self.bloom_hash_buffer.push(Builder::get_hash(key));
        Ok(())
    }

    fn finish(
        mut self: Box<Self>,
        file_writer: &mut sfa::Writer<ChecksummedWriter<BufWriter<File>>>,
    ) -> crate::Result<usize> {
        if self.bloom_hash_buffer.is_empty() {
            log::trace!("Filter writer has no buffered hashes - not building filter");
        } else {
            file_writer.start("filter")?;

            log::trace!(
                "Constructing Bloom filter with {} entries: {:?}",
                self.bloom_hash_buffer.len(),
                self.bloom_policy,
            );

            self.bloom_hash_buffer.sort_unstable();
            self.bloom_hash_buffer.dedup();

            let start = std::time::Instant::now();

            let filter_bytes = {
                use xorf::DmaSerializable as _;

                let bfuse =
                    xorf::BinaryFuse8::try_from_iterator(self.bloom_hash_buffer.into_iter())
                        .expect("construct BinaryFuse8");

                let mut filter_bytes = Vec::with_capacity(
                    xorf::BinaryFuse8::DESCRIPTOR_LEN + bfuse.dma_fingerprints().len(),
                );
                filter_bytes.resize(xorf::BinaryFuse8::DESCRIPTOR_LEN, 0u8);
                bfuse.dma_copy_descriptor_to(&mut filter_bytes);
                filter_bytes.extend_from_slice(bfuse.dma_fingerprints());
                filter_bytes
            };

            log::trace!(
                "Built Bloom filter ({}B) in {:?}",
                filter_bytes.len(),
                start.elapsed(),
            );

            Block::write_into(
                file_writer,
                &filter_bytes,
                crate::table::block::BlockType::Filter,
                CompressionType::None,
            )?;
        }

        Ok(1)
    }
}
