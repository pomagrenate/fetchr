use crate::chunk::Chunk;

pub const DEFAULT_CHUNK_SIZE: u64 = 8 * 1024 * 1024; // 8 MB
pub const MIN_CHUNK_SIZE: u64 = 256 * 1024; // 256 KB

/// Computes an optimal chunk size given total file size and connection concurrency.
///
/// Ensures enough chunks are created to pipeline across all connections evenly,
/// preventing connection starvation and tail-chunk stragglers.
pub fn calculate_chunk_size(total_bytes: u64, connections: usize) -> u64 {
    let connections = connections.max(1) as u64;
    // We aim for 2 to 4 chunks per connection to ensure smooth pipelining
    let target_chunk_count = connections * 4;
    let ideal_chunk = total_bytes / target_chunk_count;

    // Clamp chunk size between MIN_CHUNK_SIZE (256KB) and 16MB
    ideal_chunk.clamp(MIN_CHUNK_SIZE, 16 * 1024 * 1024)
}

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

    #[test]
    fn test_calculate_chunk_size_scaling() {
        // 10 MB file with 8 connections:
        // ideal = 10MB / 32 = 320 KB -> clamped to 320 KB
        let size_10mb = calculate_chunk_size(10 * 1024 * 1024, 8);
        assert!(size_10mb >= MIN_CHUNK_SIZE);
        let chunks_10mb = partition_file(10 * 1024 * 1024, size_10mb);
        assert!(chunks_10mb.len() >= 8, "Must produce at least 8 chunks for 8 connections");

        // 100 MB file with 8 connections:
        let size_100mb = calculate_chunk_size(100 * 1024 * 1024, 8);
        let chunks_100mb = partition_file(100 * 1024 * 1024, size_100mb);
        assert!(chunks_100mb.len() >= 8);

        // 5 GB file with 16 connections:
        let size_5gb = calculate_chunk_size(5 * 1024 * 1024 * 1024, 16);
        assert!(size_5gb <= 16 * 1024 * 1024);
    }
}
