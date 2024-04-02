use crate::metadata::metadata::MusicMetadata;
use crate::simple::Simple;
use crate::{info, warning, App};

use image::{load_from_memory_with_format, ImageFormat};
use notify_rust::{Notification, Timeout, Urgency};
use rand::seq::IndexedRandom;
use symphonia::core::audio::RawSampleBuffer;
use symphonia::core::codecs::CODEC_TYPE_NULL;
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use pulse::sample::{Spec, Format};
use symphonia::core::units::Time;

use std::env;
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::{mpsc, Arc, RwLock};
use std::thread::sleep;
use std::time::Duration;

#[derive(Clone)]
pub struct MusicState {
    pub duration: f64,
    pub current_time: f64,
}

pub enum Event {
    Input(crossterm::event::KeyEvent),
    SetMusicState(MusicState),
    SetMusicMetadata(MusicMetadata)
}

pub fn start_playing(tx: mpsc::Sender<Event>, app_state: Arc<RwLock<App>>) {
    let mut audio_output = {
        let volume = app_state.try_read().map_or(100, |s| s.volume);
        Simple::new(volume).expect("Failed to initialize audio")
    };

    let music_state = MusicState { duration: -1.0, current_time: 0.0 };
    let _ = tx.send(Event::SetMusicState(music_state));

    let mut next_song: Option<MusicMetadata> = None;

    while !app_state.try_read().map_or(false, |s| s.exit) {
        let queue_empty = {
            app_state.try_read().map_or(true, |s| {
                s.queue_list.try_read().map_or(true, |q| q.is_empty())
            })
        };

        let auto_playback = app_state.try_read().map_or(false, |s| s.auto_playback);

        if queue_empty && !next_song.is_some() && !auto_playback {
            sleep(Duration::from_secs(1));
            continue;
        }

        let music_state = MusicState { duration: -1.0, current_time: 0.0 };
        let _ = tx.send(Event::SetMusicState(music_state));

        if next_song.is_none() {
            next_song = {
                if auto_playback && queue_empty {
                    app_state.try_read().map_or(None, |s| {
                        s.file_list.choose(&mut rand::rng()).cloned()
                    })
                } else {
                    app_state.try_write().map_or(None, |s| {
                        s.queue_list.try_write().map_or(None, |mut q| {
                            q.pop_front()
                        })
                    })
                }
            };
        }

        if let Some(mut next_song) = next_song.take() {
            let _ = load_image(&mut next_song);
            play(&mut audio_output, &next_song, tx.clone(), app_state.clone());
        }

        let looping = app_state.try_read().map_or(false, |s| s.looping);
        if !looping {
            next_song = None;
        }

        // Reset 
        if !looping && queue_empty {
            let music_state = MusicState { duration: -1.0, current_time: 0.0 };
            let _ = tx.send(Event::SetMusicState(music_state.clone()));
        }
    }

    audio_output.destroy_stream();
}

pub fn play(audio_output: &mut Simple, song: &MusicMetadata, tx: mpsc::Sender<Event>, app_state: Arc<RwLock<App>>) {
    let track_title = song.track_title.clone().unwrap_or("Unknown".to_string());
    let artist = song.artist.clone().unwrap_or("Unknown".to_string());

    info!(format!("Playing {}", track_title).to_string());
    let current_dir = env::current_dir().unwrap_or(PathBuf::from_str("").unwrap());

    Notification::new()
        .summary(&track_title)
        .body(&artist)
        .urgency(Urgency::Low)
        .icon(format!("{}/notification-image", current_dir.display()).as_str())
        .timeout(Timeout::Milliseconds(6000))
        .show().unwrap();

    // Ew clone
    let _ = tx.send(Event::SetMusicMetadata(song.clone()));
    let music_state = MusicState { duration: -1.0, current_time: 0.0 };
    let _ = tx.send(Event::SetMusicState(music_state));

    let mut formatted = get_formatted_media(&song.path);

    let track = formatted.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL).expect("no supported tracks found");

    let track_id = track.id;

    let mut decoder = symphonia::default::get_codecs().make(&track.codec_params, &Default::default()).expect("Unsuppprted Codec");

    let codec_params = decoder.codec_params();
    let frames = codec_params.n_frames.unwrap();
    let time_base = codec_params.time_base.unwrap();

    let mut init_seek: u64 = app_state.try_read().map_or(0, |s| s.seek_to as u64);

    let mut seek_to = SeekTo::Time { time: Time::from(init_seek), track_id: Some(1) };
    let _ = formatted.seek(SeekMode::Accurate, seek_to);

    let mut stream_buffer = Vec::new();

    let mut music_state: MusicState = MusicState {
        duration: -1.0,
        current_time: -1.0,
    };

    loop {
        init_seek = app_state.try_read().map_or(0, |s| s.seek_to as u64);
        if init_seek > 0 {
            seek_to = SeekTo::Time { time: Time::from(init_seek), track_id: Some(1) };
            let _ = formatted.seek(SeekMode::Accurate, seek_to);

            if let Ok(mut state) = app_state.try_write() {
                state.seek_to = 0.0;
            }
        }

        if app_state.try_read().map_or(false, |s| s.skip_song) {
            if let Ok(mut state) = app_state.try_write() {
                state.skip_song = false;
                break;
            }
        }

        if app_state.try_read().map_or(false, |s| s.paused) {
            sleep(Duration::from_millis(200));
            continue;
        }

        handle_controls(audio_output, app_state.clone());

        let packet = match formatted.next_packet() {
            Ok(packet) => {packet},
            Err(_) => return
        };

        while !formatted.metadata().is_latest() {
            formatted.metadata().pop();
        }

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(decoded) => {
                let mut sample_buffer = RawSampleBuffer::<f32>::new(decoded.capacity() as u64, *decoded.spec());

                if audio_output.stream.is_none() {
                    let spec = Spec {
                        format: Format::F32le,
                        channels: decoded.spec().channels.count() as u8,
                        rate: decoded.spec().rate,
                    };
                    assert!(spec.is_valid());

                    audio_output.build_stream(spec).expect("stream failed to build");
                    if let Some(ref stream) = audio_output.stream {
                        stream.borrow_mut().uncork(None);
                    }
                }

                music_state.duration = time_base.calc_time(frames).seconds as f64;
                music_state.current_time = time_base.calc_time(packet.ts()).seconds as f64;

                let _ = tx.send(Event::SetMusicState(music_state.clone()));

                sample_buffer.copy_interleaved_ref(decoded);
                stream_buffer.extend_from_slice(sample_buffer.as_bytes());

                if stream_buffer.len() > 8192 {
                    audio_output.write(&stream_buffer);
                    stream_buffer.clear();
                }
            },
            Err(Error::IoError(_)) => {
                continue;
            }
            Err(Error::DecodeError(_)) => {
                continue;
            }
            Err(err) => {
                println!("{}", err);
                break;
            }
        }
    }
    return;
}

fn handle_controls(audio_output: &mut Simple, app_state: Arc<RwLock<App>>) {
    let current_app_state = app_state.read().unwrap();

    if app_state.try_read().map_or(audio_output.muted, |s| s.muted) != audio_output.muted {
        audio_output.set_mute(current_app_state.muted);
    }

    if app_state.try_read().map_or(audio_output.volume, |s| s.volume) != audio_output.volume {
        audio_output.set_volume(current_app_state.volume);
    }
}

fn get_formatted_media(path: &std::path::PathBuf) -> Box<dyn FormatReader> {
    let src = std::fs::File::open(&path).expect("Failed to open file");

    let mss = MediaSourceStream::new(Box::new(src), Default::default());

    let mut hint = Hint::new();
    if let Some(extension) = path.extension() {
        hint.with_extension(extension.to_str().unwrap());
    }

    // Use the default options for metadata and format readers.
    let meta_opts: MetadataOptions = Default::default();
    let fmt_opts: FormatOptions = Default::default();

    // Probe the media source.
    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &fmt_opts, &meta_opts)
        .expect("unsupported format");

    probed.format
}

pub fn load_image(song: &mut MusicMetadata) {
    let src = std::fs::File::open(&song.path).expect("Failed to open file");

    let mss = MediaSourceStream::new(Box::new(src), Default::default());

    let mut hint = Hint::new();
    if let Some(extension) = song.path.extension() {
        hint.with_extension(extension.to_str().unwrap());
    }

    let meta_opts: MetadataOptions = Default::default();
    let fmt_opts: FormatOptions = Default::default();

    let mut probed = symphonia::default::get_probe()
        .format(&hint, mss, &fmt_opts, &meta_opts)
        .expect("unsupported format");

    let mut metadata = MusicMetadata::default();
    metadata.path = song.path.to_path_buf();

    if let Some(metadata_rev) = probed.metadata.get().as_ref().and_then(|m| m.current()) {
        for visual in metadata_rev.visuals() {
            let data_format = match visual.media_type.as_str() {
                "image/jpeg" => ImageFormat::Jpeg,
                "image/png" => ImageFormat::Png,
                _ => ImageFormat::Jpeg,
            };

            match load_from_memory_with_format(&visual.data, data_format) {
                Ok(img) => {
                    if let Err(_) = std::fs::write("notification-image", &visual.data) {
                        warning!("Can't load image".to_string());
                    }
                    song.image = Some(img);


                }
                Err(_) => {
                    eprintln!("Failed to load image from metadata");
                }
            }
        }
    }
}

pub fn get_tags(path: &std::path::PathBuf) -> MusicMetadata {
    let src = std::fs::File::open(&path).expect("Failed to open file");

    let mss = MediaSourceStream::new(Box::new(src), Default::default());

    let mut metadata = MusicMetadata::default();
    metadata.path = path.to_path_buf();

    let mut hint = Hint::new();
    if let Some(extension) = path.extension() {
        if extension != "mp3" && extension != "m4a" {
            return metadata;
        }
        hint.with_extension(extension.to_str().unwrap());
    }


    let meta_opts: MetadataOptions = Default::default();
    let fmt_opts: FormatOptions = Default::default();

    let mut probed = symphonia::default::get_probe()
        .format(&hint, mss, &fmt_opts, &meta_opts)
        .expect("unsupported format");

    if let Some(metadata_rev) = probed.metadata.get().as_ref().and_then(|m| m.current()) {
        // Iterate over the tags and populate the metadata struct
        for tag in metadata_rev.tags() {
            match tag.std_key {
                Some(ref std_key) => {
                    match std_key {
                        symphonia::core::meta::StandardTagKey::Genre => {
                            metadata.genre = Some(tag.value.to_string());
                        },
                        symphonia::core::meta::StandardTagKey::TrackTitle => {
                            metadata.track_title = Some(tag.value.to_string());
                        }
                        symphonia::core::meta::StandardTagKey::Artist => {
                            metadata.artist = Some(tag.value.to_string());
                        }
                        symphonia::core::meta::StandardTagKey::TrackNumber => {
                            metadata.track_number = Some(tag.value.to_string());
                        }
                        symphonia::core::meta::StandardTagKey::Album => {
                            metadata.album = Some(tag.value.to_string());
                        }
                        symphonia::core::meta::StandardTagKey::DiscNumber => {
                            metadata.disc_number = Some(tag.value.to_string());
                        }
                        symphonia::core::meta::StandardTagKey::Date => {
                            metadata.date = Some(tag.value.to_string());
                        }
                        symphonia::core::meta::StandardTagKey::Lyrics => {
                            metadata.lyrics = Some(tag.value.to_string());
                        }
                        _ => {} // Handle other tags if necessary
                    }
                }
                None => {} // Handle cases where std_key is None
            }
        }
    }

    metadata
}
