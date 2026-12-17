use crate::Frame;
use std::{
    collections::VecDeque,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
};

const BLOCK: usize = 4096;
const BLOCK_BYTES: usize = BLOCK * 8;
const DEFAULT_MIB: usize = 32;
type Block = Arc<[Frame]>;
type Entry = ((u64, usize), Block);
static LIMIT: AtomicUsize = AtomicUsize::new(DEFAULT_MIB * 1024 * 1024 / BLOCK_BYTES);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static CACHE: Mutex<VecDeque<Entry>> = Mutex::new(VecDeque::new());

pub fn set_audio_cache_mib(mib: usize) {
    let count = mib.clamp(1, 256) * 1024 * 1024 / BLOCK_BYTES;
    let mut cache = CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    LIMIT.store(count, Ordering::Relaxed);
    cache.truncate(count);
}

pub(crate) struct DiskFrames {
    file: Mutex<File>,
    id: u64,
    pub len: usize,
}

impl DiskFrames {
    pub fn new(file: File, len: usize) -> Self {
        Self {
            file: Mutex::new(file),
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            len,
        }
    }

    fn block(&self, index: usize) -> io::Result<Block> {
        let key = (self.id, index);
        {
            let mut cache = CACHE
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(position) = cache.iter().position(|(id, _)| *id == key)
                && let Some(entry) = cache.remove(position)
            {
                let samples = Arc::clone(&entry.1);
                cache.push_front(entry);
                return Ok(samples);
            }
        }
        let start = index * BLOCK;
        let count = (self.len - start).min(BLOCK);
        let mut bytes = vec![0_u8; count * 8];
        {
            let mut file = self
                .file
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            file.seek(SeekFrom::Start(start as u64 * 8))?;
            file.read_exact(&mut bytes)?;
        }
        let samples: Block = bytes
            .as_chunks::<8>()
            .0
            .iter()
            .map(|bytes| {
                let [a, b, c, d, e, f, g, h] = *bytes;
                [
                    f32::from_le_bytes([a, b, c, d]),
                    f32::from_le_bytes([e, f, g, h]),
                ]
            })
            .collect::<Vec<_>>()
            .into();
        let mut cache = CACHE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(position) = cache.iter().position(|(id, _)| *id == key) {
            cache.remove(position);
        }
        cache.push_front((key, Arc::clone(&samples)));
        cache.truncate(LIMIT.load(Ordering::Relaxed));
        Ok(samples)
    }

    pub fn read(&self, mut start: usize, mut output: &mut [Frame]) -> io::Result<()> {
        while !output.is_empty() {
            let samples = self.block(start / BLOCK)?;
            let offset = start % BLOCK;
            let count = output.len().min(samples.len() - offset);
            let (destination, rest) = output.split_at_mut(count);
            destination.copy_from_slice(&samples[offset..offset + count]);
            start += count;
            output = rest;
        }
        Ok(())
    }
}

impl Drop for DiskFrames {
    fn drop(&mut self) {
        CACHE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .retain(|((id, _), _)| *id != self.id);
    }
}
