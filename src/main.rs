#![allow(warnings)]
mod audio;
use crate::audio::reader;
use crate::audio::reader::SimpleReader;
use crate::audio::reader::StreamingIterator;
use crate::audio::reader::StreamingReader;

use color_eyre::owo_colors::colors::css::OrangeRed;
use core::error;
use ratatui::crossterm::event::read;
use reqwest::blocking::Client;
use std::io::SeekFrom;
use std::process::exit;
use std::sync::atomic::Ordering;
use std::sync::RwLock;

use std::env::{self, current_dir};
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex};
use std::{any, thread};
use symphonia::core::{
    audio::{SampleBuffer, Signal, SignalSpec},
    codecs::{DecoderOptions, CODEC_TYPE_NULL},
    errors::Error,
    formats::FormatOptions,
    io::MediaSourceStream,
    probe::Hint,
};

fn audio_play() {}

fn audio_decoding(
    streamer: Arc<(Mutex<StreamingReader>, Condvar)>,
) -> Result<(), Box<dyn std::error::Error>> {
    debug!("[Audio Decode Thread]: Locking Decoder Mutex!");
    let (lock, cvar) = &*streamer;

    let mut stream = lock.lock().unwrap();
    debug!("[Audio Decode Thread]: Lock Aquired!");

    while !stream.download_ready {
        debug!("[Audio Decode Thread]: Waiting For Download Thread!");
        stream = cvar.wait(stream).unwrap();
    }

    let mut audio_data: Vec<u8> = Vec::new();

    let source = if stream.decode_index {
        &mut stream.audio_buffer_a
    } else {
        &mut stream.audio_buffer_b
    };

    debug!("[Audio Decode Thread]: Swapping Buffers!");
    std::mem::swap(source, &mut audio_data);
    debug!(
        "[Audio Decode Thread]: Audio Data From StreamingReader: {:?}",
        source
    );

    stream.decode_ready = true;

    cvar.notify_all();
    drop(stream);
    debug!("[Audio Decode Thread]: Dropping Lock!");

    let mut reader: SimpleReader = SimpleReader::new();
    reader.audio_buffer.extend_from_slice(&audio_data);
    debug!(
        "[Audio Decode Thread]: Audio Data From SimpleReader: {:?}",
        reader.audio_buffer
    );
    // let mut hint = Hint::new();
    // hint.with_extension("m4a");
    //
    // // Use the default options for metadata and format readers.
    // let format_opts = FormatOptions::default();
    // let metadata_opts = Default::default();
    //
    // let decoder_opts = DecoderOptions::default();
    //
    // loop {
    //     let (lock, cvar) = &*streamer;
    //
    //     let mut stream = lock.lock().unwrap();
    //
    //     while !stream.download_ready {
    //         stream = cvar.wait(stream).unwrap();
    //     }
    //
    //     let mut audio_data: Vec<u8> = Vec::new();
    //
    //     let source = if stream.decode_index {
    //         &mut stream.audio_buffer_a
    //     } else {
    //         &mut stream.audio_buffer_b
    //     };
    //
    //     std::mem::swap(source, &mut audio_data);
    //
    //     stream.download_ready = false;
    //
    //     drop(stream);
    //
    //     let mut reader: SimpleReader = SimpleReader::new();
    //     reader.audio_buffer.extend_from_slice(&audio_data);
    //
    //     let mss = MediaSourceStream::new(Box::new(reader), Default::default());
    //     // Probe the media source.
    //     let probe =
    //         symphonia::default::get_probe().format(&hint, mss, &format_opts, &metadata_opts)?;
    //
    //     // Get the instantiated format reader.
    //     let mut format = probe.format;
    //
    //     // Find the first audio track with a known (decodeable) codec.
    //     let track = format
    //         .tracks()
    //         .iter()
    //         .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
    //         .ok_or("\x1b[91mNo Audio Tracks Found")?;
    //
    //     let track_id = track.id;
    //     let codec_params = track.codec_params.clone();
    //
    //     info!("Codec: {:?}", codec_params.codec);
    //     info!("Sample Rate: {:?}", codec_params.sample_rate);
    //     info!("Channels: {:?}", codec_params.channels);
    //
    //     let mut decoder = symphonia::default::get_codecs().make(&codec_params, &decoder_opts)?;
    //
    //     let mut sample_count = 0;
    //     let mut sample_buffer = None;
    //     let mut all_samples: Vec<f32> = Vec::new();
    //
    //     // The decode loop.
    //     loop {
    //         // Get the next packet from the media format.
    //         let packet = match format.next_packet() {
    //             Ok(packet) => packet,
    //             Err(Error::IoError(err)) if err.kind() == std::io::ErrorKind::UnexpectedEof => {
    //                 println!("\n\x1b[92mDecoding complete!\x1b[0m");
    //                 break;
    //             }
    //             Err(err) => {
    //                 panic!("{}", err);
    //             }
    //         };
    //
    //         // Consume any new metadata that has been read since the last packet.
    //         while !format.metadata().is_latest() {
    //             // Pop the old head of the metadata queue.
    //             format.metadata().pop();
    //             // Consume the new metadata at the head of the metadata queue.
    //         }
    //
    //         //Check if packet track id is in the track
    //         if packet.track_id() != track_id {
    //             continue;
    //         }
    //
    //         match decoder.decode(&packet) {
    //             Ok(_decoded) => {
    //                 if sample_buffer.is_none() {
    //                     let spec = *_decoded.spec();
    //                     let duration = _decoded.capacity() as u64;
    //
    //                     sample_buffer = Some(SampleBuffer::<f32>::new(duration, spec));
    //                 }
    //
    //                 if let Some(buf) = &mut sample_buffer {
    //                     buf.copy_interleaved_ref(_decoded);
    //
    //                     all_samples.extend_from_slice(buf.samples());
    //                     sample_count += buf.samples().len();
    //                     println!("\x1b[93m\rDecoded {} samples", sample_count);
    //                     std::io::Write::flush(&mut std::io::stdout()).ok();
    //                 }
    //             }
    //             Err(Error::IoError(_)) => {
    //                 // The packet failed to decode due to an IO error, skip the packet.
    //                 continue;
    //             }
    //             Err(Error::DecodeError(_)) => {
    //                 // The packet failed to decode due to invalid data, skip the packet.
    //                 continue;
    //             }
    //             Err(err) => {
    //                 // An unrecoverable error occured, halt decoding.
    //                 panic!("{}", err);
    //             }
    //         }
    //     }
    // }
    return Ok(());
}

// fn audio_decoding(streamer: Arc<StreamingReader>) -> Result<(), Box<dyn std::error::Error>> {
//     // Create the media source stream.
//     let mut reader: SimpleReader = SimpleReader::new();
//     reader.audio_buffer.extend_from_slice(&streamer.snapshot());
//     let mss = MediaSourceStream::new(Box::new(reader), Default::default());
//
//     // Create a probe hint using the file's extension. [Optional]
//     let mut hint = Hint::new();
//     hint.with_extension("m4a");
//
//     // Use the default options for metadata and format readers.
//     let format_opts = FormatOptions::default();
//     let metadata_opts = Default::default();
//
//     // Probe the media source.
//     let probe = symphonia::default::get_probe().format(&hint, mss, &format_opts, &metadata_opts)?;
//
//     // Get the instantiated format reader.
//     let mut format = probe.format;
//
//     // Find the first audio track with a known (decodeable) codec.
//     let track = format
//         .tracks()
//         .iter()
//         .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
//         .ok_or("\x1b[91mNo Audio Tracks Found")?;
//
//     let track_id = track.id;
//     let codec_params = track.codec_params.clone();
//
//     info!("Codec: {:?}", codec_params.codec);
//     info!("Sample Rate: {:?}", codec_params.sample_rate);
//     info!("Channels: {:?}", codec_params.channels);
//
//     let decoder_opts = DecoderOptions::default();
//     let mut decoder = symphonia::default::get_codecs().make(&codec_params, &decoder_opts)?;
//
//     let mut sample_count = 0;
//     let mut sample_buffer = None;
//     let mut all_samples: Vec<f32> = Vec::new();
//
//     // The decode loop.
//     loop {
//         // Get the next packet from the media format.
//         let packet = match format.next_packet() {
//             Ok(packet) => packet,
//             Err(Error::IoError(err)) if err.kind() == std::io::ErrorKind::UnexpectedEof => {
//                 println!("\n\x1b[92mDecoding complete!\x1b[0m");
//                 break;
//             }
//             Err(err) => {
//                 panic!("{}", err);
//             }
//         };
//
//         // Consume any new metadata that has been read since the last packet.
//         while !format.metadata().is_latest() {
//             // Pop the old head of the metadata queue.
//             format.metadata().pop();
//             // Consume the new metadata at the head of the metadata queue.
//         }
//
//         //Check if packet track id is in the track
//         if packet.track_id() != track_id {
//             continue;
//         }
//
//         match decoder.decode(&packet) {
//             Ok(_decoded) => {
//                 if sample_buffer.is_none() {
//                     let spec = *_decoded.spec();
//                     let duration = _decoded.capacity() as u64;
//
//                     sample_buffer = Some(SampleBuffer::<f32>::new(duration, spec));
//                 }
//
//                 if let Some(buf) = &mut sample_buffer {
//                     buf.copy_interleaved_ref(_decoded);
//
//                     all_samples.extend_from_slice(buf.samples());
//                     sample_count += buf.samples().len();
//                     println!("\x1b[93m\rDecoded {} samples", sample_count);
//                     std::io::Write::flush(&mut std::io::stdout()).ok();
//                 }
//             }
//             Err(Error::IoError(_)) => {
//                 // The packet failed to decode due to an IO error, skip the packet.
//                 continue;
//             }
//             Err(Error::DecodeError(_)) => {
//                 // The packet failed to decode due to invalid data, skip the packet.
//                 continue;
//             }
//             Err(err) => {
//                 // An unrecoverable error occured, halt decoding.
//                 panic!("{}", err);
//             }
//         }
//     }
//     println!(
//         "\n\x1b[92mTotal samples decoded: {}\x1b[0m",
//         all_samples.len()
//     );
//     return Ok(());
// }
//
fn audio_fetch(url: String, mut streamer: Arc<(Mutex<StreamingReader>, Condvar)>) {
    let client = Client::new();
    let response = match client.get(&url).send() {
        Ok(response) => response,
        Err(e) => {
            error!("error getting response for content_len {}", e);
            return;
        }
    };

    let mut string: Vec<String> = Vec::new();

    let mut content_len: u64 = match (|| -> Result<u64, Box<dyn std::error::Error>> {
        Ok(response
            .headers()
            .get("content-length")
            .ok_or("missing content-length")?
            .to_str()?
            .parse::<u64>()?)
    })() {
        Ok(v) => v,
        Err(e) => {
            error!("ERROR: {e}");
            return;
        }
    };

    debug!("[Audio Pull Thread]: Content Len: {}", content_len);

    let mut audio_buffer: Vec<u8> = Vec::new();

    let iterator = audio::reader::StreamingIterator::new(content_len, 48000);
    for (start, end) in iterator {
        let mut response = match client
            .get(&url)
            .header("Range", format!("bytes={}-{}", start, end))
            .send()
        {
            Ok(response) => response,
            Err(e) => {
                error!("response error while iterating");
                continue;
            }
        };
        debug!("[Audio Pull Thread]: Response Received!");
        {
            content_len = response
                .headers()
                .get("content-length")
                .unwrap()
                .to_str()
                .unwrap()
                .parse::<u64>()
                .unwrap();
            debug!(
                "[Audio Pull Thread]: Iterated from {}-{}: Content Len: {}",
                start, end, content_len
            );

            let bytes_received = match response.copy_to(&mut audio_buffer) {
                Ok(bytes) => bytes,
                Err(_) => {
                    error!("error copy audio buffer from source");
                    continue;
                }
            };

            debug!("[Audio Pull Thread]: Bytes Received: {}", bytes_received);

            if (bytes_received != content_len) {
                error!("packet loss detected from source");
                continue;
            }

            debug!("[Audio Pull Thread]: Locking Streamer Mutex!");
            let (lock, cvar) = &*streamer;
            let mut stream = lock.lock().unwrap();
            debug!("[Audio Pull Thread]: Lock Aquired!");

            let write_buf = if stream.decode_index {
                &mut stream.audio_buffer_a
            } else {
                &mut stream.audio_buffer_b
            };

            write_buf.clear();
            write_buf.extend_from_slice(&audio_buffer);
            debug!("[Audio Pull Thread]: Extended Buffer!");

            stream.download_ready = true;
            debug!(
                "[Audio Pull Thread]: Download Flag: {}",
                stream.download_ready
            );

            debug!(
                "[Audio Pull Thread]: Decode Index Before: {}",
                stream.decode_index
            );
            stream.decode_index = !stream.decode_index;
            debug!(
                "[Audio Pull Thread]: Decode Index After: {}",
                stream.decode_index
            );
            cvar.notify_all();
            while !stream.decode_ready {
                debug!("[Audio Pull Thread]: Waiting For Decode Thread!");
                stream = cvar.wait(stream).unwrap();
            }
            debug!("[Audio Pull Thread]: Woke Up");
            std::thread::sleep(std::time::Duration::from_secs(100));
        }
        debug!("[Audio Pull Thread]: iterator start: {start} end: {end}");
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    Command::new("clear").status()?;
    info!("extracting audio url..");

    let argument: String = match env::args().nth(1) {
        Some(arg) => arg.to_string(),
        None => "https://www.youtube.com/watch?v=vJQMhj6WYZA".to_string(),
    };

    let output = Command::new("/home/neon/Downloads/clones/yt-dlp_linux")
        .args(["-f", "140", "-g", &argument])
        .output();

    let output = match output {
        Ok(o) => {
            debug!("[Audio Pull Thread]: yt-dlp_linux responsed succesfully!");
            o
        }
        Err(e) => {
            fatal!("yt-dlp_linux failed to response");
        }
    };

    let url = String::from_utf8(output.stdout)?;

    if url.len() == 0 {
        return Err("\x1b[91mFailed to get audio URL from yt-dlp\x1b[0m".into());
    }

    let reader: Arc<(Mutex<StreamingReader>, Condvar)> =
        Arc::new((Mutex::new(StreamingReader::new()), Condvar::new()));

    let audio_fetch_handle = {
        let reader = Arc::clone(&reader);
        thread::spawn(move || {
            audio_fetch(url, reader);
        })
    };

    // let ui_handle = thread::spawn(|| {
    //     audio::tui::ui();
    // });

    let audio_decoding_handle = {
        let reader = Arc::clone(&reader);
        thread::spawn(|| {
            audio_decoding(reader);
        })
    };

    audio_fetch_handle.join().unwrap();
    audio_decoding_handle.join().unwrap();

    thread::sleep(std::time::Duration::from_secs(5));
    // ui_handle.join().unwrap();
    thread::sleep(std::time::Duration::from_secs(5));
    return Ok(());
}
