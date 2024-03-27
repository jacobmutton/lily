use crate::simple::Simple;
use crate::{output, AppState, Config};

use notify_rust::{Notification, Timeout};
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
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::{mpsc, Arc, RwLock};
use std::thread::sleep;
use std::time::Duration;

#[derive(Clone)]
pub struct MusicState {
    pub path: PathBuf,
    pub muted: bool,
    pub duration: f64,
    pub current_time: f64,
}

pub enum Event {
    Input(crossterm::event::KeyEvent),
    SetSongCurrentTime(f64),
    SetMusicState(MusicState),
}

pub fn start_playing(tx: mpsc::Sender<Event>, app_state: Arc<RwLock<AppState>>) {
    let mut audio_output = {
        let volume = app_state.try_read().map_or(100, |s| s.volume);
        Simple::new(volume).expect("Failed to initialize audio")
    };

    let music_state: MusicState = {
        let state = app_state.read().expect("FAILED TO OPEN APP STATE");
        MusicState {
            muted: state.muted,
            path: state.current_song.path.clone(),
            duration: -1.0,
            current_time: -1.0,
        }
    };
    let _ = tx.send(Event::SetMusicState(music_state.clone()));

    let mut next_song: Option<String> = None;

    while !app_state.read().unwrap().exit {
        let queue_empty = {
            let state = app_state.read().expect("FAILED TO OPEN APP STATE");
            state.queue_list.try_read().map_or(true, |q| q.is_empty())
        };

        // Song may be deleted mid thing
        if queue_empty && !(next_song.is_some()) {
            sleep(Duration::from_secs(1));
            continue;
        }

        let _ = tx.send(Event::SetMusicState(music_state.clone()));

        if next_song.is_none() {
            next_song = {
                let state = app_state.write().expect("FAILED TO GET WRITE LOCK ON APP_STATE");
                let mut queue_list = state.queue_list.write().expect("FAILED TO GET WRITE LOCK ON QUEUE");
                queue_list.pop_front() // Extract song before dropping the lock
            };
        }

        if let Some(next_song) = next_song.clone() {
            let next_song_buf = PathBuf::from_str(&next_song).expect("Invalid song path.");
            play(&mut audio_output, &next_song_buf, tx.clone(), app_state.clone());
            // If, by the end of song, we are LOOPING
            // We need to play this song again
        }

        let looping = app_state.try_read().map_or(false, |s| s.looping);
        if !looping {
            next_song = None;
        }

        let _ = tx.send(Event::SetMusicState(music_state.clone()));
    }

    audio_output.destroy_stream();
}

pub fn play(audio_output: &mut Simple, path: &std::path::PathBuf, tx: mpsc::Sender<Event>, app_state: Arc<RwLock<AppState>>) {
    Notification::new()
        .summary(format!("{}", path.display()).as_str())
        .body("Artist - Album")
        .icon("/home/jacob/personal/lily/dakiti.jpg")
        .timeout(Timeout::Milliseconds(6000)) //milliseconds
        .show().unwrap();

    // Duplicate rubbish
    let current_dir = env::current_dir().unwrap();
    let mut file = File::open(format!("{}/config.toml", current_dir.display())).expect(format!("Expecting config.toml in root. Looking: {}/config.toml", current_dir.display()).as_str());
    let mut contents = String::new();

    file.read_to_string(&mut contents).unwrap();

    let config: Config = toml::from_str(&contents).unwrap();

    let mut formatted = get_formatted_media(
        &PathBuf::from_str(
            format!("{}/{}",
                config.application.src_dir,
                path.to_str().unwrap()
            ).as_str()
        ).unwrap()
    );

    let track = formatted.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL).expect("no supported tracks found");

    let track_id = track.id;

    let mut decoder = symphonia::default::get_codecs().make(&track.codec_params, &Default::default()).expect("Unsuppprted Codec");

    let codec_params = decoder.codec_params();
    let frames = codec_params.n_frames.unwrap();
    let time_base = codec_params.time_base.unwrap();

    let mut init_seek: u64 = 0;

    let mut seek_to = SeekTo::Time { time: Time::from(init_seek), track_id: Some(1) };
    let _ = formatted.seek(SeekMode::Accurate, seek_to);

    let mut stream_buffer = Vec::new();

    let mut music_state: MusicState = MusicState {
        muted: false,
        path: path.to_path_buf(),
        duration: -1.0,
        current_time: -1.0,
    };

    loop {
        if init_seek > 0 {
            seek_to = SeekTo::Time { time: Time::from(init_seek), track_id: Some(1) };
            init_seek = 0;
            let _ = formatted.seek(SeekMode::Accurate, seek_to);
        }

        if app_state.read().unwrap().paused {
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

                    music_state.duration = time_base.calc_time(frames).seconds as f64;
                    music_state.duration = time_base.calc_time(frames).seconds as f64;
                    let _ = tx.send(Event::SetMusicState(music_state.clone()));
                }

                let _ = tx.send(Event::SetSongCurrentTime(time_base.calc_time(packet.ts()).seconds as f64));

                sample_buffer.copy_interleaved_ref(decoded);
                stream_buffer.extend_from_slice(sample_buffer.as_bytes());

                // Packet being sent is too small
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
                println!("err ehre");
                println!("{}", err);
                break;
            }
        }
    }
    return;
}

fn handle_controls(audio_output: &mut Simple, app_state: Arc<RwLock<AppState>>) {
    let current_app_state = app_state.read().unwrap();

    if current_app_state.muted != audio_output.muted {
        audio_output.set_mute(current_app_state.muted);
    }

    if current_app_state.volume != audio_output.volume {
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

pub fn get_tags(path: &std::path::PathBuf) -> Vec<String> {
    let src = std::fs::File::open(&path).expect("Failed to open file");

    let mss = MediaSourceStream::new(Box::new(src), Default::default());

    let mut hint = Hint::new();
    if let Some(extension) = path.extension() {
        hint.with_extension(extension.to_str().unwrap());
    }

    let meta_opts: MetadataOptions = Default::default();
    let fmt_opts: FormatOptions = Default::default();

    let mut probed = symphonia::default::get_probe()
        .format(&hint, mss, &fmt_opts, &meta_opts)
        .expect("unsupported format");

    let mut tag_vec: Vec<String> = Vec::new();
    if let Some(metadata_rev) = probed.metadata.get().as_ref().and_then(|m| m.current()) {
        output::get_tags(metadata_rev.tags(), &mut tag_vec);
        output::get_visuals(metadata_rev.visuals(), &mut tag_vec);
    }
    tag_vec


}
