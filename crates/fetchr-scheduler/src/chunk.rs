use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChunkStatus {
    Pending,
    Downloading,
    Completed,
    Failed { retries: u32 },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Chunk {
    pub index: usize,
    pub start_offset: u64,
    pub end_offset: u64,
    pub downloaded_bytes: u64,
    pub status: ChunkStatus,
}

impl Chunk {
    pub fn new(index: usize, start_offset: u64, end_offset: u64) -> Self {
        Self {
            index,
            start_offset,
            end_offset,
            downloaded_bytes: 0,
            status: ChunkStatus::Pending,
        }
    }

    /// Total size of this chunk in bytes.
    pub fn total_size(&self) -> u64 {
        (self.end_offset - self.start_offset) + 1
    }

    /// Bytes remaining to download in this chunk.
    pub fn remaining_bytes(&self) -> u64 {
        self.total_size().saturating_sub(self.downloaded_bytes)
    }

    /// Current byte offset to request when starting/resuming HTTP range GET (`start_offset + downloaded_bytes`).
    pub fn current_request_offset(&self) -> u64 {
        self.start_offset + self.downloaded_bytes
    }

    pub fn is_completed(&self) -> bool {
        self.status == ChunkStatus::Completed || self.downloaded_bytes >= self.total_size()
    }
}
