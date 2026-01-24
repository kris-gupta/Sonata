use crate::{debug, fatal};
use std::{
    io::SeekFrom,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Condvar, Mutex, MutexGuard,
    },
};

pub struct StreamingIterator {
    pub content_size: u64,
    pub chunk_size: u64,
    pub offset: u64,
}

impl StreamingIterator {
    pub fn new(content_size: u64, chunk_size: u64) -> Self {
        return Self {
            content_size: content_size,
            chunk_size: chunk_size,
            offset: 0,
        };
    }
}

impl Iterator for StreamingIterator {
    type Item = (u64, u64);
    fn next(&mut self) -> Option<Self::Item> {
        if (self.offset >= self.content_size) {
            return None;
        }
        let start = self.offset;
        let mut end = self.offset + self.chunk_size - 1;

        if (end >= self.content_size) {
            end = self.content_size - 1;
        }

        self.offset += self.chunk_size;
        return Some((start, end));
    }
}

pub struct SimpleReader {
    pub audio_buffer: Vec<u8>,
    pub tcl: u64,
    pub position: u64,
}

impl SimpleReader {
    pub fn new(tcl: u64) -> Self {
        return Self {
            audio_buffer: Vec::<u8>::new(),
            tcl: tcl,
            position: 0,
        };
    }
}

impl symphonia::core::io::MediaSource for SimpleReader {
    fn is_seekable(&self) -> bool {
        return true;
    }

    fn byte_len(&self) -> Option<u64> {
        return Some(self.tcl as u64);
    }
}

impl std::io::Read for SimpleReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let buf_len = buf.len();

        if self.position < self.tcl && self.position > self.audio_buffer.len() as u64 {
            for byte in buf.iter_mut() {
                *byte = 0;
            }
            self.position += buf_len as u64;
            return Ok(buf_len);
        }

        if self.position >= self.audio_buffer.len() as u64 {
            return Ok(0);
        }
        let remaining = self.audio_buffer.len() - self.position as usize;
        let to_read = remaining.min(buf.len());
        let pos = self.position as usize;
        buf[..to_read].copy_from_slice(&self.audio_buffer[pos..pos + to_read]);
        self.position += to_read as u64;
        return Ok(to_read);
    }
}

impl std::io::Seek for SimpleReader {
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        debug!("[Audio Decode Thread]: Seek Position: {:?}", pos);
        match pos {
            SeekFrom::Start(offset) => {
                if (offset > self.audio_buffer.len() as u64) {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        "Seek out of bounds",
                    ));
                }
                self.position = offset as u64;
                return Ok(self.position as u64);
            }
            SeekFrom::Current(offset) => {
                let position = self.position as i64 + offset;
                if (position < 0 || position > self.tcl as i64) {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        "Seek out of bounds",
                    ));
                }
                self.position = position as u64;
                return Ok(self.position as u64);
            }
            SeekFrom::End(offset) => {
                let position = self.audio_buffer.len() as i64 + offset as i64;
                if (position < 0) {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        "Seek out of bounds",
                    ));
                }
                self.position = position as u64;
                return Ok(self.position as u64);
            }
        }
    }
}

pub struct StreamingReader {
    pub content_len: u64,
    pub decode_index: bool,
    pub download_ready: bool,
    pub decode_ready: bool,
    pub audio_buffer_a: Vec<u8>,
    pub audio_buffer_b: Vec<u8>,
}

impl StreamingReader {
    pub fn new() -> Self {
        return Self {
            content_len: 0,
            decode_index: false,
            download_ready: false,
            decode_ready: false,
            audio_buffer_a: Vec::new(),
            audio_buffer_b: Vec::new(),
        };
    }
}

pub struct DecodingReader {
    pub content_len: u32,
    pub playback_index: bool,
    pub decode_ready: bool,
    pub playback_ready: bool,
    pub samples_buffer_a: Vec<f32>,
    pub samples_buffer_b: Vec<f32>,
    pub channels: usize,
    pub sample_rate: u32,
}

impl DecodingReader {
    pub fn new() -> Self {
        return Self {
            content_len: 0,
            playback_index: false,
            decode_ready: false,
            playback_ready: false,
            samples_buffer_a: Vec::<f32>::new(),
            samples_buffer_b: Vec::<f32>::new(),
            channels: 0,
            sample_rate: 0,
        };
    }
}
