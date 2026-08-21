use crate::chunk::Chunk;

pub const DEFAULT_CHUNK_SIZE: u64 = 8 * 1024 * 1024; // 8 MB
pub const MIN_CHUNK_SIZE: u64 = 1024 * 1024; // 1 MB

/// Partitions a total file size into uniform chunk byte ranges.
pub fn partition_file(total_bytes: u64, target_chunk_size: u64) -> Vec<Chunk> {
    if total_bytes == 0 {
        return vec![];
    }

    let chunk_size = target_chunk_size.max(MIN_CHUNK_SIZE);
    let mut chunks = Vec::new();
    let mut current_offset: u64 = 0;
    let mut index = 0;

    while current_offset < total_bytes {
        let remaining = total_bytes - current_offset;
        let size = if remaining < chunk_size {
            remaining
        } else {
            chunk_size
        };

        let end_offset = current_offset + size - 1;
        chunks.push(Chunk::new(index, current_offset, end_offset));

        current_offset += size;
        index += 1;
    }

    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_partition_file() {
        let total = 20 * 1024 * 1024; // 20 MB
        let chunk_size = 8 * 1024 * 1024; // 8 MB
        let chunks = partition_file(total, chunk_size);

        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].start_offset, 0);
        assert_eq!(chunks[0].end_offset, 8388607);
        assert_eq!(chunks[0].total_size(), 8388608);

        assert_eq!(chunks[1].start_offset, 8388608);
        assert_eq!(chunks[1].end_offset, 16777215);

        assert_eq!(chunks[2].start_offset, 16777216);
        assert_eq!(chunks[2].end_offset, 20971519);
        assert_eq!(chunks[2].total_size(), 4194304);
    }
}
