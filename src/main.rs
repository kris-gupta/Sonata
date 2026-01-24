#![allow(warnings)]
mod audio;
use crate::audio::reader::DecodingReader;
use crate::audio::reader::SimpleReader;
use crate::audio::reader::StreamingIterator;
use crate::audio::reader::StreamingReader;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use reqwest::blocking::Client;

use std::env::{self, current_dir};
use std::fs;
use std::io::Write;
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

fn audio_playback(decoder: Arc<(Mutex<DecodingReader>, Condvar)>) {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or("\x1b[91mNo Output Device Found")
        .unwrap();

    loop {
        let (lock, cvar) = &*decoder;
        debug!("[Audio Playback Thread]: Locking Mutex");

        let mut decode = lock.lock().unwrap();

        debug!("[Audio Playback Thread]: Lock Aquired! Mutex Locked");

        while !decode.decode_ready {
            debug!("[Audio Playback Thread]: Waiting For Decoding Thread");
            decode = cvar.wait(decode).unwrap();
        }

        debug!("[Audio Playback Thread]: Waking Up");

        let sample_rate: u32 = decode.sample_rate as u32;
        let channels: usize = decode.channels;

        debug!("[Audio Playback Thread]: Sample Rate: {}", sample_rate);
        debug!("[Audio Playback Thread]: Channels: {}", channels);

        let source = if decode.playback_index {
            &mut decode.samples_buffer_b
        } else {
            &mut decode.samples_buffer_a
        };

        let mut samples_buf: Vec<f32> = Vec::new();

        debug!("[Audio Playback Thread]: Swapping Buffers");
        std::mem::swap(source, &mut samples_buf);
        info!(
            "[Audio Playback Thread]: Total Samples Decoded: {}",
            samples_buf.len()
        );

        decode.playback_ready = true;

        debug!(
            "[Audio Playback Thread]: Setting PlayBack Ready: {}",
            decode.playback_ready
        );

        drop(decode);
        cvar.notify_all();

        let cpal_config = cpal::StreamConfig {
            channels: channels as u16,
            sample_rate: cpal::SampleRate(sample_rate),
            buffer_size: cpal::BufferSize::Default,
        };

        let samples = Arc::new(Mutex::new(samples_buf));
        let mut position = Arc::new(Mutex::new(0_usize));
        let total_samples = samples.lock().unwrap().len();
        let position_clone = position.clone();

        let stream = device
            .build_output_stream(
                &cpal_config,
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    let mut samples = samples.lock().unwrap();
                    let mut pos = position_clone.lock().unwrap();

                    for sample in data.iter_mut() {
                        *sample = if *pos < samples.len() {
                            let s = samples[*pos];
                            *pos += 1;
                            s
                        } else {
                            0.0
                        }
                    }
                },
                |err| eprintln!("Stream Error: {}", err),
                None,
            )
            .unwrap();

        info!("[Audio PlayBack Thread]: Starting Playback");
        stream.play().unwrap();

        while *position.lock().unwrap() < total_samples {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    info!("[Audio PlayBack Thread]: PlayBack Complete!");
}

fn audio_decode(
    streamer: Arc<(Mutex<StreamingReader>, Condvar)>,
    decoding: Arc<(Mutex<DecodingReader>, Condvar)>,
) -> Result<(), Box<dyn std::error::Error>> {
    // Use the default options for metadata and format readers.

    loop {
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
            &mut stream.audio_buffer_b
        } else {
            &mut stream.audio_buffer_a
        };

        debug!("[Audio Decode Thread]: Swapping Buffers!");
        std::mem::swap(source, &mut audio_data);

        stream.decode_ready = true;
        let mut reader: SimpleReader = SimpleReader::new(stream.content_len);

        cvar.notify_all();
        drop(stream);
        debug!("[Audio Decode Thread]: Dropping Lock!");

        reader.audio_buffer.extend_from_slice(&audio_data);

        let mss = MediaSourceStream::new(Box::new(reader), Default::default());

        let format_opts = FormatOptions::default();
        let metadata_opts = Default::default();

        let decoder_opts = DecoderOptions::default();

        let mut hint = Hint::new();
        hint.with_extension("m4a");
        // Probe the media source.
        let probe = symphonia::default::get_probe()
            .format(&hint, mss, &format_opts, &metadata_opts)
            .unwrap();

        // Get the instantiated format reader.
        let mut format = probe.format;

        // Find the first audio track with a known (decodeable) codec.
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or("\x1b[91mNo Audio Tracks Found")?;

        let track_id = track.id;
        let codec_params = track.codec_params.clone();

        info!("[Audio Decode Thread]: Codec: {:?}", codec_params.codec);
        info!(
            "[Audio Decode Thread]: Sample Rate: {:?}",
            codec_params.sample_rate
        );
        info!(
            "[Audio Decode Thread]: Channels: {:?}",
            codec_params.channels
        );

        let mut decoder = symphonia::default::get_codecs().make(&codec_params, &decoder_opts)?;

        let mut sample_count = 0;
        let mut sample_buffer = None;
        let mut all_samples: Vec<f32> = Vec::new();

        debug!("[Audio Decode Thread]: Reached Decode Loop");
        // The decode loop.
        loop {
            // Get the next packet from the media format.
            let packet = match format.next_packet() {
                Ok(packet) => packet,
                Err(Error::IoError(err)) if err.kind() == std::io::ErrorKind::UnexpectedEof => {
                    info!("[Audio Decode Thread]: Decoding Complete!");
                    break;
                }
                Err(err) => {
                    panic!("{}", err);
                }
            };

            // Consume any new metadata that has been read since the last packet.
            while !format.metadata().is_latest() {
                // Pop the old head of the metadata queue.
                format.metadata().pop();
                // Consume the new metadata at the head of the metadata queue.
            }

            //Check if packet track id is in the track
            if packet.track_id() != track_id {
                continue;
            }

            match decoder.decode(&packet) {
                Ok(_decoded) => {
                    if sample_buffer.is_none() {
                        let spec = *_decoded.spec();
                        let duration = _decoded.capacity() as u64;

                        sample_buffer = Some(SampleBuffer::<f32>::new(duration, spec));
                    }

                    if let Some(buf) = &mut sample_buffer {
                        buf.copy_interleaved_ref(_decoded);

                        all_samples.extend_from_slice(buf.samples());
                        sample_count += buf.samples().len();
                        std::io::Write::flush(&mut std::io::stdout()).ok();
                    }
                }
                Err(Error::IoError(_)) => {
                    // The packet failed to decode due to an IO error, skip the packet.
                    continue;
                }
                Err(Error::DecodeError(_)) => {
                    // The packet failed to decode due to invalid data, skip the packet.
                    continue;
                }
                Err(err) => {
                    // An unrecoverable error occured, halt decoding.
                    panic!("{}", err);
                }
            }
            if (sample_count % 10000 == 0) {
                info!("[Audio Decode Thread]: {} Samples Decoded", sample_count);

                debug!("[Audio Decode Thread]: Locking Mutex");
                let (lock, cvar) = &*decoding;

                let mut decode = lock.lock().unwrap();

                debug!("[Audio Decode Thread]: Lock Aquired! Mutex Locked");

                let source = if decode.playback_index {
                    &mut decode.samples_buffer_a
                } else {
                    &mut decode.samples_buffer_b
                };
                std::mem::swap(source, &mut all_samples);

                debug!("[Audio Decode Thread]: Swapping Sample Buffers");

                decode.decode_ready = true;
                decode.sample_rate = 44100;
                decode.channels = 2;
                debug!(
                    "[Audio Decode Thread]: Decode Ready: {}",
                    decode.decode_ready
                );
                decode.playback_index = !decode.playback_index;
                debug!(
                    "[Audio Decode Thread]: Inverting PlayBack Index: {}",
                    decode.playback_index
                );

                cvar.notify_all();

                debug!("[Audio Decode Thread]: Condvar Notified All");
                while !decode.playback_ready {
                    debug!("[Audio Decode Thread]: Waiting For PlayBack Thread");
                    decode = cvar.wait(decode).unwrap();
                }
                debug!("[Audio Decode Thread]: Waking Up!");

                decode.decode_ready = false;
                decode.playback_ready = false;
                debug!(
                    "[Audio Decode Thread]: Reset Decode & PlayBack Ready: {} : {}",
                    decode.decode_ready, decode.playback_ready
                );
            }
        }
        debug!(
            "[Audio Decode Thread]: Samples: {:?}",
            &all_samples[10000..10050]
        );
    }
}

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

    let mut total_content_len: u64 = match (|| -> Result<u64, Box<dyn std::error::Error>> {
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

    debug!("[Audio Pull Thread]: Content Len: {}", total_content_len);

    let mut audio_buffer: Vec<u8> = Vec::new();

    let len: u64 = 1000000;
    let iterator = audio::reader::StreamingIterator::new(len, len);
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
            let content_len = response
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
            debug!("[Audio Pull Thread]: Bytes: {:?}", &audio_buffer[..5]);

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
            debug!("[Audio Pull Thread]: Slice: {:?}", &write_buf[..5]);
            debug!("[Audio Pull Thread]: Extended Buffer!");

            stream.download_ready = true;

            stream.decode_index = !stream.decode_index;
            stream.content_len = total_content_len;

            cvar.notify_all();
            while !stream.decode_ready {
                debug!("[Audio Pull Thread]: Waiting For Decode Thread!");
                stream = cvar.wait(stream).unwrap();
            }
            stream.decode_ready = false;
            stream.download_ready = false;
            debug!(
                "[Audio Pull Thread]: Decode Ready: {:?}",
                stream.decode_ready
            );
            debug!(
                "[Audio Pull Thread]: Download Ready: {:?}",
                stream.download_ready
            );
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
        None => "https://www.youtube.com/watch?v=b-q2CxCRv8c".to_string(),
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
    info!("[Audio Main Thread]: Url: {}", &url[..50]);

    if url.len() == 0 {
        return Err("\x1b[91mFailed to get audio URL from yt-dlp\x1b[0m".into());
    }

    let streamingReader: Arc<(Mutex<StreamingReader>, Condvar)> =
        Arc::new((Mutex::new(StreamingReader::new()), Condvar::new()));

    let decodingReader: Arc<(Mutex<DecodingReader>, Condvar)> =
        Arc::new((Mutex::new(DecodingReader::new()), Condvar::new()));

    let audio_fetch_handle = {
        let streamingReader_clone = Arc::clone(&streamingReader);
        thread::spawn(move || {
            audio_fetch(url, streamingReader_clone);
        })
    };

    // let ui_handle = thread::spawn(|| {
    //     audio::tui::ui();
    // });

    let audio_decoding_handle = {
        let streamingReader_clone = Arc::clone(&streamingReader);
        let decodingReader_clone = Arc::clone(&decodingReader);
        thread::spawn(|| {
            audio_decode(streamingReader_clone, decodingReader_clone);
        })
    };

    let audio_playback_handle = {
        let decodingReader_clone = Arc::clone(&decodingReader);
        thread::spawn(|| {
            audio_playback(decodingReader_clone);
        })
    };

    audio_fetch_handle.join().unwrap();
    audio_decoding_handle.join().unwrap();

    thread::sleep(std::time::Duration::from_secs(5));
    // ui_handle.join().unwrap();
    thread::sleep(std::time::Duration::from_secs(5));
    return Ok(());
}
